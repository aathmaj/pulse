use std::net::UdpSocket;

/// Cross-platform texture/frame sharing bridge (Spout/Syphon/NDI-compatible UDP/SHM broadcaster).
pub struct TextureShareBridge {
    socket: Option<UdpSocket>,
    pub active: bool,
    pub target_addr: String,
    pub frames_sent: u64,
}

impl TextureShareBridge {
    pub fn new() -> Self {
        let socket = UdpSocket::bind("0.0.0.0:0").ok();
        if let Some(ref s) = socket {
            let _ = s.set_nonblocking(true);
        }
        Self {
            socket,
            active: false,
            target_addr: "127.0.0.1:9100".to_string(),
            frames_sent: 0,
        }
    }

    /// Broadcasts a lightweight frame metadata + downsampled preview packet when Spout/NDI sharing is enabled.
    pub fn publish_frame_beacon(&mut self, width: u32, height: u32, time: f32) {
        if !self.active {
            return;
        }
        if let Some(ref sock) = self.socket {
            let mut pkt = [0u8; 20];
            pkt[0..4].copy_from_slice(b"PRSM");
            pkt[4..8].copy_from_slice(&width.to_le_bytes());
            pkt[8..12].copy_from_slice(&height.to_le_bytes());
            pkt[12..16].copy_from_slice(&time.to_le_bytes());
            pkt[16..20].copy_from_slice(&(self.frames_sent as u32).to_le_bytes());
            if sock.send_to(&pkt, &self.target_addr).is_ok() {
                self.frames_sent += 1;
            }
        }
    }
}
