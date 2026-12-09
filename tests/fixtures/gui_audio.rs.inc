#[cfg(test)]
impl VoiceRecorder {
    /// Supply PCM without opening a microphone in the disposable GUI fixture.
    pub(crate) fn synthetic_gui_flow() -> (Self, Arc<AtomicBool>) {
        let stop = Arc::new(AtomicBool::new(false));
        (
            Self {
                stop: stop.clone(),
                _stream: None,
                pcm: Arc::new(Mutex::new(vec![0.1; 16_000])),
                resamp: Arc::new(Mutex::new(RecResampler::new(16_000))),
                last_peak: Arc::new(Mutex::new(0.0)),
                error: Arc::new(Mutex::new(None)),
                started_at: std::time::Instant::now() - std::time::Duration::from_secs(4),
            },
            stop,
        )
    }
}
