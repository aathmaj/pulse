use ringbuf::{traits::*, HeapRb};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread;

pub struct WebcamFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub struct WebcamCapture {
    consumer: ringbuf::HeapCons<WebcamFrame>,
    stop_flag: Arc<AtomicBool>,
    pub last_error: Option<String>,
    pub latest_frame: Option<WebcamFrame>,
    pub device_index: u32,
}

impl WebcamCapture {
    pub fn start(device_index: u32) -> Self {
        let rb = HeapRb::<WebcamFrame>::new(4);
        let (mut producer, consumer) = rb.split();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_clone = stop_flag.clone();

        thread::spawn(move || {
            use nokhwa::pixel_format::RgbAFormat;
            use nokhwa::utils::{CameraIndex, RequestedFormat, RequestedFormatType};
            use nokhwa::Camera;

            let index = CameraIndex::Index(device_index);
            let requested =
                RequestedFormat::new::<RgbAFormat>(RequestedFormatType::AbsoluteHighestFrameRate);
            let mut cam = match Camera::new(index, requested) {
                Ok(c) => c,
                Err(e) => {
                    log::warn!("Webcam {device_index} open failed: {e}");
                    return;
                }
            };
            if let Err(e) = cam.open_stream() {
                log::warn!("Webcam {device_index} stream failed: {e}");
                return;
            }

            while !stop_clone.load(Ordering::Relaxed) {
                if let Ok(frame) = cam.frame() {
                    if let Ok(decoded) = frame.decode_image::<RgbAFormat>() {
                        let w = decoded.width();
                        let h = decoded.height();
                        let rgba = decoded.into_raw();
                        let _ = producer.try_push(WebcamFrame {
                            width: w,
                            height: h,
                            rgba,
                        });
                    }
                } else {
                    thread::sleep(std::time::Duration::from_millis(8));
                }
            }
        });

        Self {
            consumer,
            stop_flag,
            last_error: None,
            latest_frame: None,
            device_index,
        }
    }

    pub fn poll_latest(&mut self) -> Option<&WebcamFrame> {
        while let Some(frame) = self.consumer.try_pop() {
            self.latest_frame = Some(frame);
        }
        self.latest_frame.as_ref()
    }
}

impl Drop for WebcamCapture {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
    }
}
