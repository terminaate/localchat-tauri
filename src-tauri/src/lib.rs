use specta_typescript::Typescript;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tauri::{Manager, RunEvent, async_runtime};

use crate::peer::state::PeerState;

pub(crate) mod peer;

pub fn builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        // We recommend returning errors as a value rather than throwing, so a failed
        // command resolves to `{ status: "error"; error: E }` and the frontend can
        // handle every case exhaustively. The default just rejects the promise.
        .error_handling(tauri_specta::ErrorHandlingMode::Result)
        .commands(tauri_specta::collect_commands![
            peer::commands::send_message,
            peer::commands::send_direct_message,
            peer::commands::start_peer
        ])
        .events(tauri_specta::collect_events![
            peer::events::NewMessageEvent,
            peer::events::PeerConnectedEvent,
            peer::events::PeerDisconnectedEvent
        ])
}

pub fn export_bindings(builder: &tauri_specta::Builder<tauri::Wry>, dir: &std::path::Path) {
    builder
        .export(Typescript::default(), dir.join("bindings.ts"))
        .expect("failed to export the TypeScript bindings");
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Needed for iroh's post-quantum key exchange - https://www.iroh.computer/blog/iroh-post-quantum-handshakes
    // Or in other words - some cryptography shit i know nothing about
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

    let builder = builder();

    // Only export the bindings on development builds.
    #[cfg(debug_assertions)]
    export_bindings(
        &builder,
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src"),
    );

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(builder.invoke_handler())
        //         .setup(move |app| {
        //             let handle = app.handle().clone();
        //
        //             async_runtime::spawn(async move {
        //                 if let Err(err) = start_peer(handle, task_shutdown).await {
        //                     eprintln!("[peer error] {err:#}");
        //                 }
        //             });
        //
        //             Ok(())
        //         })
        .setup(move |app| {
            builder.mount_events(app)?;

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while running tauri application");

    let exiting = Arc::new(AtomicBool::new(false));

    app.run(move |app_handle, event| {
        if let RunEvent::ExitRequested { api, .. } = event {
            if exiting.swap(true, Ordering::SeqCst) {
                return;
            }
            api.prevent_exit();

            let handle = app_handle.clone();
            async_runtime::spawn(async move {
                let state = handle.state::<PeerState>();
                let mut guard = state.0.lock().await;
                let _ = guard.shutdown().await;

                println!("Shutted down peer");

                handle.exit(0);
            });
        }
    });
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn export_ts_bindings() {
        export_bindings(
            &builder(),
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src"),
        );
    }
}
