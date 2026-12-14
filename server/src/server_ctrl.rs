use crate::api::build_router;
use crate::AppState;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use tokio::runtime::Handle;
use tokio::sync::{oneshot, Mutex as AsyncMutex};
use tokio::task::JoinHandle;

const PREFERRED_PORT: u16 = 18475;
const FALLBACK_PORT_END: u16 = 18495;

#[derive(Debug, Clone)]
pub struct ServerStatus {
    pub running: bool,
    pub url: String,
    pub port: u16,
}

struct RunningInstance {
    port: u16,
    shutdown_tx: oneshot::Sender<()>,
    task: JoinHandle<()>,
}

pub struct ServerController {
    rt: Handle,
    app_state: Arc<AppState>,
    op_lock: AsyncMutex<()>,
    inner: Mutex<Option<RunningInstance>>,
    preferred_port: Mutex<u16>,
}

impl ServerController {
    pub fn new(rt: Handle, app_state: Arc<AppState>) -> Self {
        Self {
            rt,
            app_state,
            op_lock: AsyncMutex::new(()),
            inner: Mutex::new(None),
            preferred_port: Mutex::new(PREFERRED_PORT),
        }
    }

    pub fn status(&self) -> ServerStatus {
        let guard = self.inner.lock().unwrap();
        if let Some(inst) = guard.as_ref() {
            ServerStatus {
                running: true,
                port: inst.port,
                url: format!("http://127.0.0.1:{}", inst.port),
            }
        } else {
            let port = *self.preferred_port.lock().unwrap();
            ServerStatus {
                running: false,
                port,
                url: format!("http://127.0.0.1:{}", port),
            }
        }
    }

    pub fn start(&self) -> Result<ServerStatus, String> {
        self.rt.block_on(self.start_async())
    }

    pub fn stop(&self) -> ServerStatus {
        self.rt.block_on(self.stop_async())
    }

    pub fn restart(&self) -> Result<ServerStatus, String> {
        self.rt.block_on(self.restart_async())
    }

    pub async fn start_async(&self) -> Result<ServerStatus, String> {
        let _op = self.op_lock.lock().await;
        self.start_locked().await
    }

    pub async fn stop_async(&self) -> ServerStatus {
        let _op = self.op_lock.lock().await;
        self.stop_locked().await
    }

    pub async fn restart_async(&self) -> Result<ServerStatus, String> {
        let _op = self.op_lock.lock().await;
        self.stop_locked().await;
        tokio::time::sleep(std::time::Duration::from_millis(80)).await;
        self.start_locked().await
    }

    async fn start_locked(&self) -> Result<ServerStatus, String> {
        {
            let guard = self.inner.lock().unwrap();
            if let Some(inst) = guard.as_ref() {
                return Ok(ServerStatus {
                    running: true,
                    port: inst.port,
                    url: format!("http://127.0.0.1:{}", inst.port),
                });
            }
        }

        let start_port = *self.preferred_port.lock().unwrap();
        let router = build_router(self.app_state.clone());

        let mut ports: Vec<u16> = vec![start_port];
        for p in PREFERRED_PORT..=FALLBACK_PORT_END {
            if p != start_port {
                ports.push(p);
            }
        }

        let mut bound: Option<(TcpListener, u16)> = None;
        for port in ports {
            let addr = SocketAddr::from(([127, 0, 0, 1], port));
            if let Ok(listener) = TcpListener::bind(addr).await {
                bound = Some((listener, port));
                break;
            }
        }

        let (listener, bound_port) = bound.ok_or_else(|| {
            format!(
                "Could not bind to 127.0.0.1 on any port in {}..={}",
                PREFERRED_PORT, FALLBACK_PORT_END
            )
        })?;

        *self.preferred_port.lock().unwrap() = bound_port;
        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

        let task = self.rt.spawn(async move {
            let server = axum::serve(listener, router).with_graceful_shutdown(async {
                let _ = shutdown_rx.await;
            });
            if let Err(err) = server.await {
                eprintln!("WBIFMS HTTP server error: {}", err);
            }
        });

        *self.inner.lock().unwrap() = Some(RunningInstance {
            port: bound_port,
            shutdown_tx,
            task,
        });

        Ok(ServerStatus {
            running: true,
            port: bound_port,
            url: format!("http://127.0.0.1:{}", bound_port),
        })
    }

    async fn stop_locked(&self) -> ServerStatus {
        let running = { self.inner.lock().unwrap().take() };
        if let Some(inst) = running {
            let _ = inst.shutdown_tx.send(());
            let _ = inst.task.await;
        }
        let port = *self.preferred_port.lock().unwrap();
        ServerStatus {
            running: false,
            port,
            url: format!("http://127.0.0.1:{}", port),
        }
    }
}
