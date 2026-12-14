// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use crate::notifications::notification::Notification;
#[cfg(not(feature = "dist-windows-xp"))]
use smol::{fs::File, io::AsyncWriteExt, lock::Mutex};
#[cfg(feature = "dist-windows-xp")]
use std::{fs::File, io::Write, sync::Mutex};
use std::{path::Path, sync::Arc};

#[derive(Debug)]
pub struct NotificationList {
    inner: Vec<Notification>,
    log: Option<Arc<Mutex<File>>>,
}

impl NotificationList {
    pub fn new(data_dir: &Path) -> Self {
        let log = {
            let path = data_dir.join("log.txt");

            std::fs::File::create(path)
                .map(|f| Arc::new(Mutex::new(File::from(f))))
                .ok()
        };

        NotificationList {
            inner: Vec::new(),
            log,
        }
    }

    pub fn push(&mut self, notification: Notification) {
        println!("{notification}");

        if let Some(log) = &self.log {
            let log = log.clone();
            let s = format!("{notification}\n");

            #[cfg(not(feature = "dist-windows-xp"))]
            smol::spawn(async move {
                let _ = log.lock().await.write_all(s.as_bytes()).await;
            })
            .detach();

            // smol::spawn starts async-io's global reactor, which requires
            // NtCancelIoFileEx (Vista+). Do not start it on XP.
            #[cfg(feature = "dist-windows-xp")]
            if let Ok(mut log) = log.lock() {
                let _ = log.write_all(s.as_bytes());
            }
        }

        self.inner.push(notification);
    }

    pub fn close(&mut self, index: usize) {
        self.inner.remove(index);
    }

    pub fn has_notifications(&self) -> bool {
        !self.inner.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Notification> {
        self.inner.iter()
    }
}
