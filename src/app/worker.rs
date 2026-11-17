//! Run blocking filesystem work outside iced's event thread.
pub fn run<T: Send + 'static, M: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
    message: impl Fn(Result<T, String>) -> M + Send + 'static,
) -> iced::Task<M> {
    let (sender, receiver) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = sender.send(work());
    });
    iced::Task::perform(
        async move {
            receiver
                .await
                .unwrap_or_else(|_| Err("Фоновая операция прервана".into()))
        },
        message,
    )
}
