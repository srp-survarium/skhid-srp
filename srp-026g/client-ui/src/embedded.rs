//! All art comes from the mounted SWF, including the small movies in
//! Picture.shown and SrpWeaponPreview. Loader.loadBytes works inside AVM2.
//! An attempted URL load must never fall through to a local filesystem.
#![forbid(unsafe_code)]

use async_channel::{Receiver, Sender};
use ruffle_core::{
    backend::navigator::{
        ErrorResponse, NavigationMethod, NavigatorBackend, NullSpawner, OwnedFuture, Request,
        SuccessResponse,
    },
    indexmap::IndexMap,
    loader::Error,
    socket::{ConnectionState, SocketAction, SocketHandle},
};
use std::time::Duration;
use url::{ParseError, Url};

pub(crate) struct Embedded(pub NullSpawner);

impl NavigatorBackend for Embedded {
    fn navigate_to_url(
        &self,
        _: &str,
        _: &str,
        _: Option<(NavigationMethod, IndexMap<String, String>)>,
    ) {
    }

    fn fetch(&self, request: Request) -> OwnedFuture<Box<dyn SuccessResponse>, ErrorResponse> {
        Box::pin(async move {
            Err(ErrorResponse {
                url: request.url().to_owned(),
                error: Error::Cancelled,
            })
        })
    }

    fn resolve_url(&self, url: &str) -> Result<Url, ParseError> {
        Url::parse(url)
    }

    fn spawn_future(&mut self, future: OwnedFuture<(), Error>) {
        self.0.spawn_local(future);
    }

    fn pre_process_url(&self, url: Url) -> Url {
        url
    }

    fn connect_socket(
        &mut self,
        _: String,
        _: u16,
        _: Duration,
        handle: SocketHandle,
        _: Receiver<Vec<u8>>,
        sender: Sender<SocketAction>,
    ) {
        let _ = sender.try_send(SocketAction::Connect(handle, ConnectionState::Failed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ruffle_core::backend::navigator::NullExecutor;
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn only_embedded_data_can_load() {
        let mut jobs = NullExecutor::new();
        let mut host = Embedded(jobs.spawner());
        let completed = Rc::new(Cell::new(0));
        for url in [
            "file:///movie.swf",
            "https://example.invalid/icon",
            "../other",
        ] {
            let response = host.fetch(Request::get(url.into()));
            let count = completed.clone();
            host.spawn_future(Box::pin(async move {
                assert!(matches!(
                    response.await,
                    Err(ErrorResponse {
                        error: Error::Cancelled,
                        ..
                    })
                ));
                count.set(count.get() + 1);
                Ok(())
            }));
        }
        jobs.run();
        assert_eq!(completed.get(), 3);
        let id = SocketHandle::default();
        let (_, outgoing) = async_channel::bounded(1);
        let (sender, events) = async_channel::bounded(1);
        host.connect_socket(String::new(), 0, Duration::ZERO, id, outgoing, sender);
        assert_eq!(
            events.try_recv(),
            Ok(SocketAction::Connect(id, ConnectionState::Failed))
        );
    }
}
