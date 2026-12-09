// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use crate::{message::Message, util::fs::recursive_file_scan};
use iced::Task;
use rfd::AsyncFileDialog;
use smol::unblock;
use std::{ffi::OsStr, path::PathBuf};
use twbm_common::util::sanitize_title;
use twbm_games::{game::Game, import_entry::keep_valid_games};
use wii_disc_info::game_id::GameID;

#[derive(Clone)]
pub(super) struct Filter<'a> {
    pub(super) name: &'a str,
    pub(super) extensions: &'a [&'a str],
}

#[rustfmt::skip]
const IN_GAME_FILTER_WITH_ZIP: Filter<'static> = Filter {
    name: "Wii/NGC rom",
    extensions: &[
        "iso", "gcm", "wia", "rvz", "wbfs", "ciso", "gcz", "tgc", "zip",
        "ISO", "GCM", "WIA", "RVZ", "WBFS", "CISO", "GCZ", "TGC", "ZIP",
    ]
};

#[rustfmt::skip]
const IN_GAME_FILTER: Filter<'static> = Filter {
    name: "Wii/NGC rom",
    extensions: &[
        "iso", "gcm", "wia", "rvz", "wbfs", "ciso", "gcz", "tgc",
        "ISO", "GCM", "WIA", "RVZ", "WBFS", "CISO", "GCZ", "TGC",
    ],
};

#[rustfmt::skip]
const OUT_GAME_FILTERS: &[Filter<'static>] = &[
    Filter { name: "RVZ", extensions: &["rvz"] },
    Filter { name: "ISO", extensions: &["iso", "gcm"] },
    Filter { name: "WIA", extensions: &["wia"] },
    Filter { name: "WBFS", extensions: &["wbfs"] },
    Filter { name: "CISO", extensions: &["ciso"] },
    Filter { name: "GCZ", extensions: &["gcz"] },
    Filter { name: "TGC", extensions: &["tgc"] },
];

#[rustfmt::skip]
const IN_APP_FILTER: Filter<'static> = Filter {
    name: "Homebrew app",
    extensions: &[
        "zip",
        "ZIP"
    ],
};

#[rustfmt::skip]
const IN_WIILOAD_FILTER: Filter<'static> = Filter {
    name: "Homebrew app",
    extensions: &[
        "zip", "dol", "elf",
        "ZIP", "DOL", "ELF",
    ],
};

pub fn init_file_dialog_task() -> Task<AsyncFileDialog> {
    iced::window::oldest()
        .and_then(|id| iced::window::run(id, |w| rfd::AsyncFileDialog::new().set_parent(w)))
}

#[cfg(not(all(target_os = "windows", feature = "dist-windows-xp")))]
async fn pick_folder(base: AsyncFileDialog, title: &'static str) -> Option<PathBuf> {
    base.set_title(title).pick_folder().await.map(PathBuf::from)
}

#[cfg(all(target_os = "windows", feature = "dist-windows-xp"))]
async fn pick_folder(_base: AsyncFileDialog, title: &'static str) -> Option<PathBuf> {
    // Use a fresh thread so COM can be initialized as an STA even if other
    // blocking jobs have initialized their worker threads as MTA.
    let (sender, receiver) = smol::channel::bounded(1);
    std::thread::spawn(move || {
        let result = super::xp_folder_dialog::pick_folder(title);
        let _ = sender.send_blocking(result);
    });
    receiver.recv().await.ok().flatten()
}

#[cfg(not(all(target_os = "windows", feature = "dist-windows-xp")))]
async fn pick_file(
    base: AsyncFileDialog,
    title: &'static str,
    filter: Filter<'static>,
) -> Option<PathBuf> {
    base.set_title(title)
        .add_filter(filter.name, filter.extensions)
        .pick_file()
        .await
        .map(PathBuf::from)
}

#[cfg(not(all(target_os = "windows", feature = "dist-windows-xp")))]
async fn pick_files(
    base: AsyncFileDialog,
    title: &'static str,
    filter: Filter<'static>,
) -> Vec<PathBuf> {
    base.set_title(title)
        .add_filter(filter.name, filter.extensions)
        .pick_files()
        .await
        .into_iter()
        .flatten()
        .map(PathBuf::from)
        .collect()
}

#[cfg(not(all(target_os = "windows", feature = "dist-windows-xp")))]
async fn save_file(
    base: AsyncFileDialog,
    title: &'static str,
    filename: String,
    filters: &'static [Filter<'static>],
) -> Option<PathBuf> {
    filters
        .iter()
        .fold(base, |dialog, filter| {
            dialog.add_filter(filter.name, filter.extensions)
        })
        .set_title(title)
        .set_file_name(filename)
        .save_file()
        .await
        .map(PathBuf::from)
}

// Run common dialogs on separate threads, keeping the iced event loop responsive.
#[cfg(all(target_os = "windows", feature = "dist-windows-xp"))]
async fn xp_file_task(title: &'static str, filters: Vec<Filter<'static>>, multiple: bool, filename: Option<String>) -> Vec<PathBuf> {
    let (sender, receiver) = smol::channel::bounded(1);
    std::thread::spawn(move || {
        let result = super::xp_file_dialog::select(title, &filters, multiple, filename.as_deref());
        let _ = sender.send_blocking(result);
    });
    receiver.recv().await.unwrap_or_default()
}

#[cfg(all(target_os = "windows", feature = "dist-windows-xp"))]
async fn pick_file(_base: AsyncFileDialog, title: &'static str, filter: Filter<'static>) -> Option<PathBuf> {
    xp_file_task(title, vec![filter], false, None).await.into_iter().next()
}

#[cfg(all(target_os = "windows", feature = "dist-windows-xp"))]
async fn pick_files(_base: AsyncFileDialog, title: &'static str, filter: Filter<'static>) -> Vec<PathBuf> {
    xp_file_task(title, vec![filter], true, None).await
}

#[cfg(all(target_os = "windows", feature = "dist-windows-xp"))]
async fn save_file(_base: AsyncFileDialog, title: &'static str, filename: String, filters: &'static [Filter<'static>]) -> Option<PathBuf> {
    xp_file_task(title, filters.to_vec(), false, Some(filename)).await.into_iter().next()
}

pub fn make_pick_mount_point_dialog_task(base: AsyncFileDialog) -> Task<Message> {
    Task::perform(
        pick_folder(base, "Select Drive/Mount Point"),
        |res| match res {
            Some(path) => Message::MountPointPicked(path),
            None => Message::NoOp,
        },
    )
}

pub fn make_pick_homebrew_apps_dialog_task(base: AsyncFileDialog) -> Task<Message> {
    Task::perform(
        pick_files(base, "Select Homebrew App(s) to import", IN_APP_FILTER),
        |res| match res {
            paths if !paths.is_empty() => Message::ImportHomebrewApps(paths),
            _ => Message::NoOp,
        },
    )
}

pub fn make_pick_in_out_dialogs_task(base: AsyncFileDialog) -> Task<Message> {
    Task::perform(
        async move {
            let in_path = pick_file(base.clone(), "Select Game to convert", IN_GAME_FILTER).await?;

            let file_stem = in_path.file_stem().and_then(OsStr::to_str)?;
            let rvz_filename = format!("{file_stem}.rvz");

            let out_path = save_file(
                base,
                "Save converted game to",
                rvz_filename,
                OUT_GAME_FILTERS,
            )
            .await?;

            Some((in_path, out_path))
        },
        |opt| match opt {
            Some((in_path, out_path)) => Message::ConvertGame(in_path, out_path),
            None => Message::NoOp,
        },
    )
}

pub fn make_pick_games_dialog_task(
    base: AsyncFileDialog,
    existing_ids: Box<[GameID]>,
) -> Task<Message> {
    Task::perform(
        async move {
            let paths = pick_files(base, "Select Game(s) to import", IN_GAME_FILTER_WITH_ZIP).await;
            unblock(move || keep_valid_games(paths, &existing_ids)).await
        },
        Message::PickedGames,
    )
}

pub fn make_pick_games_recursively_dialog_task(
    base: AsyncFileDialog,
    existing_ids: Box<[GameID]>,
) -> Task<Message> {
    Task::perform(
        async move {
            let res = pick_folder(base, "Select a directory containing game(s) to import").await;

            if let Some(path) = res {
                unblock(move || {
                    let games = recursive_file_scan(&path, IN_GAME_FILTER_WITH_ZIP.extensions);
                    keep_valid_games(games, &existing_ids)
                })
                .await
            } else {
                Vec::new()
            }
        },
        Message::PickedGames,
    )
}

pub fn make_pick_export_game_dest_dialog_task(base: AsyncFileDialog, game: Game) -> Task<Message> {
    let ascii_title = twbm_idmap::get_ascii_title(game.id()).unwrap_or(game.title());
    let filename = sanitize_title(ascii_title) + ".rvz";

    Task::perform(
        save_file(
            base,
            "Select where you want to export the game",
            filename,
            OUT_GAME_FILTERS,
        ),
        move |opt| match opt {
            Some(path) => Message::ExportGame(game, path),
            None => Message::NoOp,
        },
    )
}

pub fn make_pick_file_to_wiiload_dialog_task(base: AsyncFileDialog) -> Task<Message> {
    Task::perform(
        pick_file(base, "Select a file to send via wiiload", IN_WIILOAD_FILTER),
        |opt| match opt {
            Some(path) => Message::SendViaWiiload(path),
            None => Message::NoOp,
        },
    )
}
