use ringbuf::{traits::*, HeapRb};
use std::collections::HashMap;
use std::net::UdpSocket;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread;

#[derive(Debug, Clone)]
pub struct MidiEvent {
    pub channel: u8,
    pub cc: u8,
    pub value: f32,
}

pub struct MidiEngine {
    consumer: ringbuf::HeapCons<MidiEvent>,
    _conn: Option<midir::MidiInputConnection<()>>,
    pub values: HashMap<(u8, u8), f32>,
    pub last_note: f32,
    pub port_name: String,
}

impl MidiEngine {
    pub fn new() -> Self {
        let rb = HeapRb::<MidiEvent>::new(256);
        let (mut producer, consumer) = rb.split();
        let mut port_name = "None".to_string();

        let conn = (|| -> Option<midir::MidiInputConnection<()>> {
            let midi_in = midir::MidiInput::new("PrismStudio").ok()?;
            let ports = midi_in.ports();
            let port = ports.first()?;
            if let Ok(name) = midi_in.port_name(port) {
                port_name = name;
            }
            midi_in
                .connect(
                    port,
                    "prism-midi",
                    move |_stamp, msg, _| {
                        if msg.len() >= 3 {
                            let status = msg[0] & 0xF0;
                            let ch = msg[0] & 0x0F;
                            if status == 0xB0 {
                                // Control Change
                                let _ = producer.try_push(MidiEvent {
                                    channel: ch,
                                    cc: msg[1],
                                    value: msg[2] as f32 / 127.0,
                                });
                            } else if status == 0x90 && msg[2] > 0 {
                                // Note On -> store as cc 255
                                let _ = producer.try_push(MidiEvent {
                                    channel: ch,
                                    cc: 255,
                                    value: msg[1] as f32 / 127.0,
                                });
                            }
                        }
                    },
                    (),
                )
                .ok()
        })();

        Self {
            consumer,
            _conn: conn,
            values: HashMap::new(),
            last_note: 0.0,
            port_name,
        }
    }

    pub fn poll(&mut self) {
        while let Some(ev) = self.consumer.try_pop() {
            if ev.cc == 255 {
                self.last_note = ev.value;
            } else {
                self.values.insert((ev.channel, ev.cc), ev.value);
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct OscEvent {
    pub address: String,
    pub args: Vec<f32>,
}

pub struct OscEngine {
    consumer: ringbuf::HeapCons<OscEvent>,
    stop_flag: Arc<AtomicBool>,
    pub port: u16,
    pub values: HashMap<String, Vec<f32>>,
}

impl OscEngine {
    pub fn start(port: u16) -> Self {
        let rb = HeapRb::<OscEvent>::new(256);
        let (mut producer, consumer) = rb.split();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_clone = stop_flag.clone();

        thread::spawn(move || {
            let addr = format!("0.0.0.0:{port}");
            let sock = match UdpSocket::bind(&addr) {
                Ok(s) => s,
                Err(e) => {
                    log::warn!("OSC bind {addr} failed: {e}");
                    return;
                }
            };
            let _ = sock.set_read_timeout(Some(std::time::Duration::from_millis(50)));
            let mut buf = [0u8; 4096];

            while !stop_clone.load(Ordering::Relaxed) {
                if let Ok((size, _)) = sock.recv_from(&mut buf) {
                    if let Ok((_, packet)) = rosc::decoder::decode_udp(&buf[..size]) {
                        Self::push_packet(packet, &mut producer);
                    }
                }
            }
        });

        Self {
            consumer,
            stop_flag,
            port,
            values: HashMap::new(),
        }
    }

    fn push_packet(packet: rosc::OscPacket, producer: &mut ringbuf::HeapProd<OscEvent>) {
        match packet {
            rosc::OscPacket::Message(msg) => {
                let args: Vec<f32> = msg
                    .args
                    .into_iter()
                    .filter_map(|a| match a {
                        rosc::OscType::Float(f) => Some(f),
                        rosc::OscType::Int(i) => Some(i as f32),
                        rosc::OscType::Double(d) => Some(d as f32),
                        rosc::OscType::Bool(b) => Some(if b { 1.0 } else { 0.0 }),
                        _ => None,
                    })
                    .collect();
                if !args.is_empty() {
                    let _ = producer.try_push(OscEvent {
                        address: msg.addr,
                        args,
                    });
                }
            }
            rosc::OscPacket::Bundle(b) => {
                for p in b.content {
                    Self::push_packet(p, producer);
                }
            }
        }
    }

    pub fn poll(&mut self) {
        while let Some(ev) = self.consumer.try_pop() {
            self.values.insert(ev.address, ev.args);
        }
    }
}

impl Drop for OscEngine {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
    }
}
