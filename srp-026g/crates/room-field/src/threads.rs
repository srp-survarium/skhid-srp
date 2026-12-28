//! Work shared out among a few threads.

use std::sync::Mutex;

/// The threads of a run: the machine has other things to do.
pub const THREADS: usize = 4;

/// `work` on each piece of `of`, `size` long (the last one maybe less), with its number.
pub fn each_chunk<T: Send>(of: &mut [T], size: usize, work: impl Fn(usize, &mut [T]) + Sync) {
    let pieces = Mutex::new(of.chunks_mut(size).enumerate());
    std::thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(|| {
                loop {
                    let piece = pieces.lock().expect("no thread stopped").next();
                    let Some((number, piece)) = piece else { return };
                    work(number, piece);
                }
            });
        }
    });
}
