mod composer;
mod markdown;

use composer::{ComposerTarget, Composers, Draft};

use eframe::egui;
use egui::text::{CCursor, CCursorRange};
use egui::{Color32, CornerRadius, Margin, Stroke};
use relaypod_client::watch::{self, TargetPhase};
use relaypod_client::{
    mcp_config_snippet, spawn_runtime, ActiveWorker, ClientCommand, ClientRuntime, WorkspaceState,
};
use relaypod_core::{
    ActivityState, AgentConfig, ApprovalDecision, ApprovalRequest, Channel, CreatedIdentity,
    EffortLevel, Identity, IdentityKind, Message, PermissionLevel, SearchHit, SearchMessagesQuery,
    UpdateChannelRequest, UpdateIdentityRequest, DEFAULT_SEARCH_LIMIT,
};
use shadcn_egui::components::alert::{Alert, AlertVariant};
use shadcn_egui::components::badge::{Badge, BadgeVariant};
use shadcn_egui::components::button::{Button as ShadcnButton, ButtonSize, ButtonVariant};
use shadcn_egui::components::card::{card_content, Card};
use shadcn_egui::components::checkbox::Checkbox;
use shadcn_egui::components::dialog::{footer as dialog_footer, Dialog};
use shadcn_egui::components::input::Input;
use shadcn_egui::components::label::Label as ShadcnLabel;
use shadcn_egui::components::select::{Select, SelectSize};
use shadcn_egui::components::separator::Separator;
use shadcn_egui::components::textarea::Textarea;
use shadcn_egui::icons::lucide;
use shadcn_egui::Theme as ShadcnTheme;
use std::time::{Duration, Instant};

const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/icon-256.png");

fn load_app_icon() -> Option<egui::IconData> {
    eframe::icon_data::from_png_bytes(APP_ICON_PNG).ok()
}

fn load_logo_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let icon = load_app_icon()?;
    let image = egui::ColorImage::from_rgba_unmultiplied(
        [icon.width as usize, icon.height as usize],
        &icon.rgba,
    );
    Some(ctx.load_texture("relaypod_logo", image, egui::TextureOptions::LINEAR))
}

fn main() -> eframe::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "relaypod_client=info,relaypod_ui=info".into()),
        )
        .init();

    match watch::ensure_default_config() {
        Ok((path, true)) => {
            tracing::info!(path = %path.display(), "Initialized default RelayPod config");
        }
        Ok(_) => {}
        Err(err) => {
            tracing::warn!(error = %err, "Failed to initialize default ~/.config/relaypod directory");
        }
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1180.0, 760.0])
        .with_title("RelayPod");
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "RelayPod",
        options,
        Box::new(|cc| Ok(Box::new(RelayPodApp::new(cc)))),
    )
}

#[derive(Default)]
struct MentionState {
    selected_idx: usize,
    dismissed_span: Option<(usize, String)>,
    last_popup_rect: Option<egui::Rect>,
}

struct AgentEditDraft {
    id: String,
    handle: String,
    runner: String,
    harness: String,
    model: String,
    effort: Option<EffortLevel>,
    permission_level: Option<PermissionLevel>,
    args: String,
    exec: String,
    cwd: String,
    prompt: String,
    instructions_file: String,
    max_sessions: String,
    auto_ack: bool,
    drain_on_start: bool,
    cooldown_secs: String,
    description: String,
}

fn form_field<R>(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.add(ShadcnLabel::new(label));
    ui.add_space(5.0);
    add(ui)
}

impl AgentEditDraft {
    fn new_blank() -> Self {
        Self {
            id: String::new(),
            handle: String::new(),
            runner: "herdr".to_string(),
            harness: String::new(),
            model: String::new(),
            effort: None,
            permission_level: None,
            args: String::new(),
            exec: String::new(),
            cwd: String::new(),
            prompt: String::new(),
            instructions_file: String::new(),
            max_sessions: String::new(),
            auto_ack: false,
            drain_on_start: true,
            cooldown_secs: String::new(),
            description: String::new(),
        }
    }

    fn from_identity(id: &Identity) -> Self {
        let cfg = id.agent_config.as_ref();
        Self {
            id: id.id.clone(),
            handle: id.handle.clone(),
            runner: cfg
                .and_then(|c| c.runner.clone())
                .unwrap_or_else(|| "herdr".to_string()),
            harness: cfg.and_then(|c| c.harness.clone()).unwrap_or_default(),
            model: cfg.and_then(|c| c.model.clone()).unwrap_or_default(),
            effort: cfg.and_then(|c| c.effort),
            permission_level: cfg.and_then(|c| c.permission_level),
            args: cfg.and_then(|c| c.args.clone()).unwrap_or_default(),
            exec: cfg.and_then(|c| c.exec.clone()).unwrap_or_default(),
            cwd: cfg.and_then(|c| c.cwd.clone()).unwrap_or_default(),
            prompt: cfg.and_then(|c| c.prompt.clone()).unwrap_or_default(),
            instructions_file: cfg
                .and_then(|c| c.instructions_file.clone())
                .unwrap_or_default(),
            max_sessions: cfg
                .and_then(|c| c.max_sessions)
                .map(|n| n.to_string())
                .unwrap_or_default(),
            auto_ack: cfg.and_then(|c| c.auto_ack).unwrap_or(false),
            drain_on_start: cfg.and_then(|c| c.drain_on_start).unwrap_or(true),
            cooldown_secs: cfg
                .and_then(|c| c.cooldown_secs)
                .filter(|&n| n > 0)
                .map(|n| n.to_string())
                .unwrap_or_default(),
            description: cfg.and_then(|c| c.description.clone()).unwrap_or_default(),
        }
    }

    fn max_sessions_valid(&self) -> bool {
        self.max_sessions.trim().is_empty() || self.max_sessions.trim().parse::<usize>().is_ok()
    }

    fn cooldown_valid(&self) -> bool {
        self.cooldown_secs.trim().is_empty() || self.cooldown_secs.trim().parse::<u64>().is_ok()
    }

    fn to_agent_config(&self, is_create: bool) -> AgentConfig {
        let parsed_max = self
            .max_sessions
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|&n| n > 0);
        let parsed_cooldown = if is_create {
            self.cooldown_secs
                .trim()
                .parse::<u64>()
                .ok()
                .filter(|&n| n > 0)
        } else {
            self.cooldown_secs.trim().parse::<u64>().ok().or(Some(0))
        };
        // On create, omit blank `args` so the server populates default non-interactive harness args.
        let args = if is_create && self.args.trim().is_empty() {
            None
        } else {
            Some(self.args.clone())
        };
        let cwd = if is_create && self.cwd.trim().is_empty() {
            None
        } else {
            Some(self.cwd.clone())
        };
        let model = if self.model.trim().is_empty() {
            None
        } else {
            Some(self.model.clone())
        };
        AgentConfig {
            runner: Some(self.runner.clone()),
            harness: Some(self.harness.clone()),
            model,
            effort: self.effort,
            permission_level: self.permission_level,
            args,
            exec: Some(self.exec.clone()),
            cwd,
            prompt: Some(self.prompt.clone()),
            instructions_file: Some(self.instructions_file.clone()),
            max_sessions: parsed_max,
            auto_ack: Some(self.auto_ack),
            drain_on_start: Some(self.drain_on_start),
            cooldown_secs: parsed_cooldown,
            description: Some(self.description.clone()),
        }
    }

    fn render_fields(&mut self, ui: &mut egui::Ui, id_prefix: &str, is_create: bool) {
        let cooldown_valid = self.cooldown_valid();
        let max_sessions_valid = self.max_sessions_valid();
        let palette = *ShadcnTheme::current(ui.ctx()).palette();

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.add(ShadcnLabel::new("Runner"));
            ui.add_space(8.0);
            let runners = ["herdr", "exec"];
            let mut selected = usize::from(self.runner != "herdr");
            let select_id = format!("{id_prefix}_runner");
            if ui
                .add(Select::new(&select_id, &mut selected, &runners).size(SelectSize::Sm))
                .changed()
            {
                self.runner = runners[selected].to_string();
            }
        });

        ui.add_space(10.0);
        form_field(ui, "Harness", |ui| {
            ui.add(
                Input::new(&mut self.harness)
                    .hint("claude, codex, gemini, agy, pi...")
                    .max_width(f32::INFINITY),
            );
        });

        ui.add_space(10.0);
        form_field(ui, "Model (optional)", |ui| {
            ui.add(
                Input::new(&mut self.model)
                    .hint("e.g. claude-opus-4-6, gpt-5.3-codex")
                    .max_width(f32::INFINITY),
            );
        });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.add(ShadcnLabel::new("Effort"));
            ui.add_space(6.0);
            let effort_labels = ["Default", "Low", "Medium", "High", "Max"];
            let mut effort_idx = match self.effort {
                None => 0,
                Some(EffortLevel::Low) => 1,
                Some(EffortLevel::Medium) => 2,
                Some(EffortLevel::High) => 3,
                Some(EffortLevel::Max) => 4,
            };
            let effort_id = format!("{id_prefix}_effort");
            if ui
                .add(Select::new(&effort_id, &mut effort_idx, &effort_labels).size(SelectSize::Sm))
                .changed()
            {
                self.effort = match effort_idx {
                    1 => Some(EffortLevel::Low),
                    2 => Some(EffortLevel::Medium),
                    3 => Some(EffortLevel::High),
                    4 => Some(EffortLevel::Max),
                    _ => None,
                };
            }

            ui.add_space(12.0);
            ui.add(ShadcnLabel::new("Permissions"));
            ui.add_space(6.0);
            let perm_labels = ["Default", "Ask", "Auto-edit", "Full auto"];
            let mut perm_idx = match self.permission_level {
                None => 0,
                Some(PermissionLevel::Ask) => 1,
                Some(PermissionLevel::AutoEdit) => 2,
                Some(PermissionLevel::FullAuto) => 3,
            };
            let perm_id = format!("{id_prefix}_permissions");
            if ui
                .add(Select::new(&perm_id, &mut perm_idx, &perm_labels).size(SelectSize::Sm))
                .changed()
            {
                self.permission_level = match perm_idx {
                    1 => Some(PermissionLevel::Ask),
                    2 => Some(PermissionLevel::AutoEdit),
                    3 => Some(PermissionLevel::FullAuto),
                    _ => None,
                };
            }
        });

        ui.add_space(10.0);
        form_field(ui, "Description", |ui| {
            ui.add(
                Input::new(&mut self.description)
                    .hint("Role / capabilities for routing")
                    .max_width(f32::INFINITY),
            );
        });

        ui.add_space(10.0);
        form_field(
            ui,
            if is_create {
                "Extra args (optional, power users)"
            } else {
                "Extra args (passed to harness on new sessions)"
            },
            |ui| {
                ui.add(
                    Input::new(&mut self.args)
                        .hint("Additional CLI flags for this harness")
                        .max_width(f32::INFINITY),
                );
            },
        );

        ui.add_space(10.0);
        form_field(ui, "Working directory (cwd)", |ui| {
            ui.add(
                Input::new(&mut self.cwd)
                    .hint("<data_dir>/workspace (from config.yaml)")
                    .max_width(f32::INFINITY),
            );
        });

        ui.add_space(10.0);
        egui::CollapsingHeader::new("Advanced options")
            .id_salt(format!("{id_prefix}_advanced"))
            .show(ui, |ui| {
                ui.add_space(6.0);
                if self.runner != "herdr" {
                    form_field(ui, "Custom exec command (optional)", |ui| {
                        ui.add(
                            Input::new(&mut self.exec)
                                .hint("Only needed for custom harnesses")
                                .max_width(f32::INFINITY),
                        );
                    });
                    ui.add_space(8.0);
                }
                ui.horizontal(|ui| {
                    ui.add(ShadcnLabel::new("Cooldown (secs):"));
                    ui.add(
                        Input::new(&mut self.cooldown_secs)
                            .hint("0")
                            .invalid(!cooldown_valid)
                            .max_width(64.0),
                    );
                    ui.add_space(8.0);
                    ui.add(ShadcnLabel::new("Max sessions:"));
                    ui.add(
                        Input::new(&mut self.max_sessions)
                            .hint("∞")
                            .invalid(!max_sessions_valid)
                            .max_width(64.0),
                    );
                });
                if !cooldown_valid {
                    ui.add_space(4.0);
                    ui.colored_label(
                        palette.destructive,
                        "Cooldown must be a non-negative integer.",
                    );
                }
                if !max_sessions_valid {
                    ui.add_space(4.0);
                    ui.colored_label(
                        palette.destructive,
                        "Max sessions must be a non-negative integer.",
                    );
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add(Checkbox::new(&mut self.auto_ack));
                    ui.add(ShadcnLabel::new("Auto-ack on exit 0"));
                    ui.add_space(12.0);
                    ui.add(Checkbox::new(&mut self.drain_on_start));
                    ui.add(ShadcnLabel::new("Drain unread on start"));
                });
                ui.add_space(8.0);
                form_field(ui, "Instructions file", |ui| {
                    ui.add(
                        Input::new(&mut self.instructions_file)
                            .hint("Default from config.yaml (instructions_file)")
                            .max_width(f32::INFINITY),
                    );
                });
                ui.add_space(8.0);
                form_field(ui, "Custom prompt template", |ui| {
                    ui.add(
                        Textarea::new(&mut self.prompt)
                            .hint_text("Leave empty to use default RelayPod prompt")
                            .desired_width(f32::INFINITY),
                    );
                });
            });
    }
}

/// Pure `egui` presentation layer over `relaypod_client::{WorkspaceState, ClientRuntime}`.
struct RelayPodApp {
    runtime: ClientRuntime,
    state: WorkspaceState,
    logo_texture: Option<egui::TextureHandle>,

    // View-only form inputs & modal flags
    server_url: String,
    token: String,
    show_unread_drawer: bool,

    composers: Composers,
    send_error: Option<String>,
    channel_mention: MentionState,
    thread_mention: MentionState,
    right_panel_open_seq: u64,
    last_right_pane_kind: RightPaneKind,
    last_min_window_width: f32,

    show_new_channel_modal: bool,
    new_channel_name: String,
    new_channel_desc: String,

    show_new_identity_modal: bool,
    new_identity_kind: IdentityKind,
    new_identity_draft: AgentEditDraft,
    new_identity_watch_locally: bool,
    last_created_identity: Option<CreatedIdentity>,
    last_created_watcher_note: Option<Result<String, String>>,

    pending_delete_message: Option<Message>,
    pending_delete_channel: Option<Channel>,
    pending_delete_identity: Option<Identity>,
    pending_regenerate_token: Option<Identity>,
    regenerated_token: Option<CreatedIdentity>,
    regenerated_watcher_note: Option<Result<String, String>>,
    channel_edit: Option<Channel>,
    identity_edit: Option<AgentEditDraft>,

    show_watcher_modal: bool,
    watcher_auto_start: bool,
    remember_connection: bool,
    save_connection_on_connect: bool,

    channel_search: String,
    channels_section: CollapsibleSection,
    archived_channels_section: CollapsibleSection,
    search: MessageSearchState,
    pending_thread_scroll_to: Option<String>,
    pending_channel_scroll_to: Option<(String, String)>,
}

impl RelayPodApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_style(&cc.egui_ctx);
        let logo_texture = load_logo_texture(&cc.egui_ctx);

        let egui_ctx = cc.egui_ctx.clone();
        let runtime = spawn_runtime(move || egui_ctx.request_repaint());

        let file_cfg = match watch::load_optional_config(None) {
            Ok(Some((_, cfg))) => Some(cfg),
            Ok(None) => None,
            Err(err) => {
                tracing::warn!(error = %err, "Failed to read ~/.config/relaypod/config.yaml on startup");
                None
            }
        };

        let server_url = std::env::var("RELAYPOD_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| file_cfg.as_ref().and_then(|c| c.url.clone()))
            .unwrap_or_else(|| watch::DEFAULT_SERVER_URL.to_string());
        let token = std::env::var("RELAYPOD_TOKEN")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| file_cfg.as_ref().and_then(|c| c.token.clone()))
            .unwrap_or_default();

        if !token.is_empty() {
            runtime.send(ClientCommand::Connect {
                base_url: server_url.clone(),
                token: token.clone(),
            });
        }

        Self {
            runtime,
            state: WorkspaceState::default(),
            logo_texture,
            server_url,
            token,
            show_unread_drawer: false,
            composers: Composers::default(),
            send_error: None,
            channel_mention: MentionState::default(),
            thread_mention: MentionState::default(),
            right_panel_open_seq: 0,
            last_right_pane_kind: RightPaneKind::None,
            last_min_window_width: 0.0,
            show_new_channel_modal: false,
            new_channel_name: String::new(),
            new_channel_desc: String::new(),
            show_new_identity_modal: false,
            new_identity_kind: IdentityKind::Agent,
            new_identity_draft: AgentEditDraft::new_blank(),
            new_identity_watch_locally: true,
            last_created_identity: None,
            last_created_watcher_note: None,
            pending_delete_message: None,
            pending_delete_channel: None,
            pending_delete_identity: None,
            pending_regenerate_token: None,
            regenerated_token: None,
            regenerated_watcher_note: None,
            channel_edit: None,
            identity_edit: None,
            show_watcher_modal: false,
            watcher_auto_start: true,
            remember_connection: true,
            save_connection_on_connect: false,
            channel_search: String::new(),
            channels_section: CollapsibleSection::new(true),
            archived_channels_section: CollapsibleSection::new(false),
            search: MessageSearchState::default(),
            pending_thread_scroll_to: None,
            pending_channel_scroll_to: None,
        }
    }

    fn drain_events(&mut self) {
        while let Some(ev) = self.runtime.try_recv() {
            let effects = self.state.apply(ev);
            if let Some((request_id, result)) = effects.message_post_result {
                if self.composers.finish(request_id, result.is_ok()) {
                    if let Err(error) = result {
                        self.send_error = Some(error);
                    }
                }
            }
            if let Some((request_id, result)) = effects.search_results {
                self.search.apply_result(request_id, result);
            }
            for cmd in effects.commands {
                self.runtime.send(cmd);
            }
            if effects.just_connected {
                if self.save_connection_on_connect {
                    self.save_connection_on_connect = false;
                    if let Err(err) = watch::default_config_path().and_then(|path| {
                        watch::upsert_client_connection_in_config(
                            &path,
                            &self.server_url,
                            Some(&self.token),
                        )
                    }) {
                        tracing::warn!(error = %err, "Failed to save connection to ~/.config/relaypod/config.yaml");
                    }
                }
                if self.watcher_auto_start {
                    self.runtime.send(ClientCommand::StartWatcher {
                        default_url: self.server_url.clone(),
                        config_path: None,
                    });
                }
            }
            if effects.channel_just_created {
                self.show_new_channel_modal = false;
                self.new_channel_name.clear();
                self.new_channel_desc.clear();
            }
            if let Some(created) = effects.identity_just_created {
                if created.identity.kind == IdentityKind::Agent && self.new_identity_watch_locally {
                    match watch::default_config_path().and_then(|path| {
                        watch::upsert_watcher_token_in_config(
                            &path,
                            &self.server_url,
                            &created.identity.handle,
                            &created.token,
                        )
                        .map(|()| path)
                    }) {
                        Ok(path) => {
                            self.watcher_auto_start = true;
                            self.runtime.send(ClientCommand::ReloadWatcher {
                                default_url: self.server_url.clone(),
                                config_path: None,
                            });
                            self.last_created_watcher_note = Some(Ok(format!(
                                "Saved '{}' to {} and started local watcher.",
                                created.identity.handle,
                                path.display()
                            )));
                        }
                        Err(err) => {
                            self.last_created_watcher_note =
                                Some(Err(format!("Failed to update config.yaml: {err}")));
                        }
                    }
                } else {
                    self.last_created_watcher_note = None;
                }
                self.last_created_identity = Some(created);
                self.new_identity_draft = AgentEditDraft::new_blank();
            }
            if let Some(regenerated) = effects.token_just_regenerated {
                let rotated_self = self
                    .state
                    .me
                    .as_ref()
                    .is_some_and(|me| me.id == regenerated.identity.id);
                if rotated_self {
                    self.token = regenerated.token.clone();
                }
                if regenerated.identity.kind == IdentityKind::Agent {
                    let key = self
                        .state
                        .watcher
                        .token_name_for_identity(&regenerated.identity.id)
                        .map(ToString::to_string)
                        .unwrap_or_else(|| regenerated.identity.handle.clone());
                    self.regenerated_watcher_note =
                        match watch::default_config_path().and_then(|path| {
                            watch::update_watcher_token_in_config(&path, &key, &regenerated.token)
                                .map(|updated| (path, updated))
                        }) {
                            Ok((path, true)) => {
                                if self.state.watcher.running || self.watcher_auto_start {
                                    self.runtime.send(ClientCommand::ReloadWatcher {
                                        default_url: self.server_url.clone(),
                                        config_path: None,
                                    });
                                }
                                Some(Ok(format!(
                                    "Updated '{key}' in {} and reloaded local watcher.",
                                    path.display()
                                )))
                            }
                            Ok((_, false)) => None,
                            Err(err) => Some(Err(format!("Failed to update config.yaml: {err}"))),
                        };
                } else if rotated_self {
                    self.regenerated_watcher_note =
                        match watch::default_config_path().and_then(|path| {
                            watch::update_client_token_in_config(&path, &regenerated.token)
                                .map(|updated| (path, updated))
                        }) {
                            Ok((path, true)) => {
                                Some(Ok(format!("Updated saved token in {}.", path.display())))
                            }
                            Ok((_, false)) => None,
                            Err(err) => Some(Err(format!("Failed to update config.yaml: {err}"))),
                        };
                } else {
                    self.regenerated_watcher_note = None;
                }
                self.regenerated_token = Some(regenerated);
            }
        }
    }

    fn select_channel(&mut self, channel_id: String) {
        let cmd = self.state.select_channel(channel_id);
        self.runtime.send(cmd);
    }

    fn open_thread_in_right_pane(&mut self, thread_id: String, scroll_to: Option<String>) {
        self.search.open = false;
        self.show_unread_drawer = false;
        self.pending_thread_scroll_to = scroll_to;
        self.runtime.send(ClientCommand::LoadThread {
            message_id: thread_id,
        });
    }

    fn is_admin(&self) -> bool {
        self.state
            .me
            .as_ref()
            .is_some_and(|me| me.kind == IdentityKind::Human && me.is_admin)
    }

    fn can_manage_channels(&self) -> bool {
        self.state
            .me
            .as_ref()
            .is_some_and(|me| me.kind == IdentityKind::Human)
    }

    fn can_delete_channel(&self, channel: &Channel) -> bool {
        self.state.me.as_ref().is_some_and(|me| {
            me.kind == IdentityKind::Human
                && (me.is_admin || channel.created_by.as_deref() == Some(me.id.as_str()))
        })
    }

    fn can_rename_identity(&self, identity: &Identity) -> bool {
        identity.kind == IdentityKind::Agent
            && self.state.me.as_ref().is_some_and(|me| {
                me.kind == IdentityKind::Human
                    && identity.owner_id.as_deref() == Some(me.id.as_str())
            })
    }

    fn can_delete_identity(&self, identity: &Identity) -> bool {
        self.state.me.as_ref().is_some_and(|me| {
            if me.kind != IdentityKind::Human {
                return false;
            }
            match identity.kind {
                IdentityKind::Agent => identity.owner_id.as_deref() == Some(me.id.as_str()),
                IdentityKind::Human => me.is_admin && identity.id != me.id,
            }
        })
    }

    fn can_regenerate_token(&self, identity: &Identity) -> bool {
        self.state.me.as_ref().is_some_and(|me| {
            if me.kind != IdentityKind::Human {
                return false;
            }
            if me.is_admin {
                return true;
            }
            identity.kind == IdentityKind::Agent
                && identity.owner_id.as_deref() == Some(me.id.as_str())
        })
    }

    fn can_delete_message(&self, msg: &Message) -> bool {
        if msg.parent_id.is_some() {
            return false;
        }
        self.state.me.as_ref().is_some_and(|me| {
            if me.kind != IdentityKind::Human {
                return false;
            }
            if me.is_admin || msg.author_id == me.id {
                return true;
            }
            msg.author_kind == IdentityKind::Agent
                && self
                    .state
                    .identities
                    .iter()
                    .find(|i| i.id == msg.author_id)
                    .and_then(|i| i.owner_id.as_deref())
                    == Some(me.id.as_str())
        })
    }

    fn render_channel_row(&mut self, ui: &mut egui::Ui, channel: &Channel) {
        let selected = self.state.selected_channel_id.as_deref() == Some(channel.id.as_str());
        let mut row = ui.selectable_label(selected, format!("# {}", channel.name));
        if !channel.description.trim().is_empty() {
            row = row.on_hover_text(&channel.description);
        }
        if row.clicked() {
            self.select_channel(channel.id.clone());
        }

        if self.can_manage_channels() {
            row.context_menu(|ui| {
                if ui
                    .add(
                        ShadcnButton::new("Edit channel")
                            .variant(ButtonVariant::Ghost)
                            .size(ButtonSize::Sm),
                    )
                    .clicked()
                {
                    self.channel_edit = Some(channel.clone());
                    ui.close();
                }
                let archive = !channel.archived;
                if ui
                    .add(
                        ShadcnButton::new(if archive { "Archive" } else { "Unarchive" })
                            .variant(ButtonVariant::Ghost)
                            .size(ButtonSize::Sm),
                    )
                    .clicked()
                {
                    self.runtime.send(ClientCommand::UpdateChannel {
                        channel_id: channel.id.clone(),
                        request: UpdateChannelRequest {
                            archived: Some(archive),
                            ..Default::default()
                        },
                    });
                    ui.close();
                }
                if self.can_delete_channel(channel)
                    && ui
                        .add(
                            ShadcnButton::new("Delete")
                                .variant(ButtonVariant::Destructive)
                                .size(ButtonSize::Sm),
                        )
                        .clicked()
                {
                    self.pending_delete_channel = Some(channel.clone());
                    ui.close();
                }
            });
        }
    }

    fn render_connect_screen(&mut self, ui: &mut egui::Ui) {
        let palette = *ShadcnTheme::current(ui.ctx()).palette();
        egui::CentralPanel::default().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(80.0);
                if let Some(ref tex) = self.logo_texture {
                    ui.add(
                        egui::Image::from_texture(tex)
                            .fit_to_exact_size(egui::vec2(64.0, 64.0))
                            .corner_radius(CornerRadius::same(14)),
                    );
                    ui.add_space(10.0);
                }
                ui.heading("RelayPod");
                ui.label(
                    egui::RichText::new("Shared message board for humans & AI agents")
                        .color(palette.muted_foreground),
                );
                ui.add_space(20.0);

                ui.allocate_ui(egui::vec2(440.0, 0.0), |ui| {
                    Card::new().show(ui, |ui| {
                        card_content(ui, |ui| {
                            let url_resp = form_field(ui, "Server URL", |ui| {
                                ui.add(
                                    Input::new(&mut self.server_url)
                                        .hint("http://127.0.0.1:8787")
                                        .max_width(f32::INFINITY),
                                )
                            });
                            if is_non_loopback_http(&self.server_url) {
                                ui.add_space(6.0);
                                Alert::new()
                                    .icon(lucide::ALERT_TRIANGLE)
                                    .title("Plaintext HTTP")
                                    .description(
                                        "Connecting over plaintext http:// to a non-local host",
                                    )
                                    .show(ui, |_| {});
                            }
                            ui.add_space(10.0);
                            let token_resp = form_field(ui, "Bearer Token", |ui| {
                                ui.add(
                                    Input::new(&mut self.token)
                                        .password(true)
                                        .hint("rp_...")
                                        .max_width(f32::INFINITY),
                                )
                            });
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                ui.add(Checkbox::new(&mut self.remember_connection));
                                ui.add(ShadcnLabel::new(
                                    "Save URL & token to ~/.config/relaypod/config.yaml",
                                ));
                            });
                            let enter_pressed = (url_resp.lost_focus() || token_resp.lost_focus())
                                && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            ui.add_space(12.0);
                            let can_connect = !self.token.trim().is_empty();
                            if (ui
                                .add_enabled(can_connect, ShadcnButton::new("Connect"))
                                .clicked()
                                || enter_pressed)
                                && can_connect
                            {
                                self.state.status_error = None;
                                self.save_connection_on_connect = self.remember_connection;
                                self.runtime.send(ClientCommand::Connect {
                                    base_url: self.server_url.clone(),
                                    token: self.token.clone(),
                                });
                            }
                            if let Some(err) = &self.state.status_error {
                                ui.add_space(8.0);
                                Alert::new()
                                    .variant(AlertVariant::Destructive)
                                    .icon(lucide::ALERT_CIRCLE)
                                    .title("Connection failed")
                                    .description(err.as_str())
                                    .show(ui, |_| {});
                            }
                        });
                    });
                });
            });
        });
    }

    fn render_modals(&mut self, ctx: &egui::Context) {
        if self.show_new_channel_modal {
            let mut open = true;
            let mut close = false;
            Dialog::new("new_channel", "New Channel")
                .width(460.0)
                .show(ctx, &mut open, |ui| {
                    form_field(ui, "Channel name (without #)", |ui| {
                        ui.add(
                            Input::new(&mut self.new_channel_name)
                                .hint("general")
                                .max_width(f32::INFINITY),
                        );
                    });
                    ui.add_space(10.0);
                    let desc_valid = render_channel_description_input(
                        ui,
                        "new_channel",
                        &mut self.new_channel_desc,
                    );
                    dialog_footer(ui, |ui| {
                        if ui
                            .add(ShadcnButton::new("Cancel").variant(ButtonVariant::Outline))
                            .clicked()
                        {
                            close = true;
                        }
                        if ui
                            .add_enabled(
                                !self.new_channel_name.trim().is_empty() && desc_valid,
                                ShadcnButton::new("Create"),
                            )
                            .clicked()
                        {
                            self.runtime.send(ClientCommand::CreateChannel {
                                name: self.new_channel_name.clone(),
                                description: self.new_channel_desc.clone(),
                            });
                        }
                    });
                });
            if close || !open {
                self.show_new_channel_modal = false;
            }
        }

        if self.show_new_identity_modal {
            let mut open = true;
            let mut close = false;
            let is_admin = self.is_admin();
            if !is_admin {
                self.new_identity_kind = IdentityKind::Agent;
            }
            let max_sessions_valid = self.new_identity_draft.max_sessions_valid();
            let cooldown_valid = self.new_identity_draft.cooldown_valid();
            let title = if is_admin {
                "Register Identity"
            } else {
                "Register Agent"
            };

            Dialog::new("new_identity", title)
                .width(480.0)
                .show(ctx, &mut open, |ui| {
                    let palette = *ShadcnTheme::current(ui.ctx()).palette();
                    if is_admin {
                        ui.horizontal(|ui| {
                            ui.add(ShadcnLabel::new("Kind:"));
                            let kinds = ["Agent", "Human"];
                            let mut idx = usize::from(self.new_identity_kind == IdentityKind::Human);
                            if ui
                                .add(Select::new("new_identity_kind", &mut idx, &kinds).size(SelectSize::Sm))
                                .changed()
                            {
                                self.new_identity_kind = if idx == 0 {
                                    IdentityKind::Agent
                                } else {
                                    IdentityKind::Human
                                };
                            }
                        });
                        ui.add_space(6.0);
                    }

                    let is_agent = self.new_identity_kind == IdentityKind::Agent;

                    egui::ScrollArea::vertical()
                        .max_height(440.0)
                        .show(ui, |ui| {
                            form_field(
                                ui,
                                if is_agent {
                                    "Handle (e.g. claude-dev)"
                                } else {
                                    "Handle (e.g. alice)"
                                },
                                |ui| {
                                    ui.add(
                                        Input::new(&mut self.new_identity_draft.handle)
                                            .hint(if is_agent { "claude-dev" } else { "alice" })
                                            .max_width(f32::INFINITY),
                                    );
                                },
                            );

                            if is_agent {
                                self.new_identity_draft.render_fields(ui, "new_agent", true);
                                ui.add_space(10.0);
                                ui.horizontal(|ui| {
                                    ui.add(Checkbox::new(&mut self.new_identity_watch_locally));
                                    ui.add(ShadcnLabel::new(
                                        "Watch on this machine (save to ~/.config/relaypod/config.yaml)",
                                    ));
                                });
                            }
                        });

                    if let Some(created) = &self.last_created_identity {
                        ui.add_space(8.0);
                        ui.add(Separator::new());
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.colored_label(
                                Color32::LIGHT_GREEN,
                                format!(
                                    "Created @{} — save this token now:",
                                    created.identity.handle
                                ),
                            );
                            if ui
                                .add(
                                    ShadcnButton::new("Copy token")
                                        .variant(ButtonVariant::Outline)
                                        .size(ButtonSize::Xs)
                                        .icon(lucide::COPY),
                                )
                                .clicked()
                            {
                                ui.ctx().copy_text(created.token.clone());
                            }
                        });
                        ui.add_space(4.0);
                        let mut tok = created.token.clone();
                        ui.add(Input::new(&mut tok).max_width(f32::INFINITY));

                        if let Some(ref note) = self.last_created_watcher_note {
                            ui.add_space(4.0);
                            match note {
                                Ok(msg) => {
                                    ui.colored_label(Color32::LIGHT_GREEN, msg);
                                }
                                Err(err) => {
                                    ui.colored_label(palette.destructive, err);
                                }
                            }
                        }

                        if created.identity.kind == IdentityKind::Agent {
                            ui.add_space(4.0);
                            let cfg_line =
                                format!("    {}: {}", created.identity.handle, created.token);
                            if self.last_created_watcher_note.is_none() {
                                ui.label(
                                    egui::RichText::new(
                                        "Add under watcher.agent_tokens in ~/.config/relaypod/config.yaml:",
                                    )
                                    .size(11.5)
                                    .color(palette.muted_foreground),
                                );
                            }
                            ui.horizontal(|ui| {
                                if ui
                                    .add(
                                        ShadcnButton::new("Copy config line")
                                            .variant(ButtonVariant::Outline)
                                            .size(ButtonSize::Xs)
                                            .icon(lucide::COPY),
                                    )
                                    .clicked()
                                {
                                    ui.ctx().copy_text(cfg_line.clone());
                                }
                                if ui
                                    .add(
                                        ShadcnButton::new("Copy MCP JSON")
                                            .variant(ButtonVariant::Outline)
                                            .size(ButtonSize::Xs)
                                            .icon(lucide::COPY),
                                    )
                                    .clicked()
                                {
                                    ui.ctx().copy_text(mcp_config_snippet(
                                        &self.server_url,
                                        &created.token,
                                    ));
                                }
                            });
                        }
                    }

                    let can_create = !self.new_identity_draft.handle.trim().is_empty()
                        && (!is_agent || (max_sessions_valid && cooldown_valid));
                    dialog_footer(ui, |ui| {
                        if ui
                            .add(ShadcnButton::new("Close").variant(ButtonVariant::Outline))
                            .clicked()
                        {
                            close = true;
                        }
                        if ui
                            .add_enabled(can_create, ShadcnButton::new("Create"))
                            .clicked()
                        {
                            let agent_config = if is_agent {
                                Some(Box::new(self.new_identity_draft.to_agent_config(true)))
                            } else {
                                None
                            };
                            self.runtime.send(ClientCommand::CreateIdentity {
                                handle: self.new_identity_draft.handle.clone(),
                                kind: self.new_identity_kind,
                                agent_config,
                            });
                        }
                    });
                });
            if close || !open {
                self.show_new_identity_modal = false;
                self.last_created_identity = None;
                self.last_created_watcher_note = None;
            }
        }

        if let Some(channel) = &mut self.channel_edit {
            let mut save = false;
            let mut open = true;
            let mut close = false;
            Dialog::new("edit_channel", "Edit channel")
                .width(460.0)
                .show(ctx, &mut open, |ui| {
                    form_field(ui, "Name", |ui| {
                        ui.add(Input::new(&mut channel.name).max_width(f32::INFINITY));
                    });
                    ui.add_space(10.0);
                    let desc_valid = render_channel_description_input(
                        ui,
                        "edit_channel",
                        &mut channel.description,
                    );
                    dialog_footer(ui, |ui| {
                        if ui
                            .add(ShadcnButton::new("Cancel").variant(ButtonVariant::Outline))
                            .clicked()
                        {
                            close = true;
                        }
                        save = ui
                            .add_enabled(
                                !channel.name.trim().is_empty() && desc_valid,
                                ShadcnButton::new("Save"),
                            )
                            .clicked();
                    });
                });
            if save {
                self.runtime.send(ClientCommand::UpdateChannel {
                    channel_id: channel.id.clone(),
                    request: UpdateChannelRequest {
                        name: Some(channel.name.clone()),
                        description: Some(channel.description.clone()),
                        ..Default::default()
                    },
                });
            }
            if save || close || !open {
                self.channel_edit = None;
            }
        }

        if let Some(draft) = &mut self.identity_edit {
            let mut save = false;
            let mut open = true;
            let mut close = false;
            let max_sessions_valid = draft.max_sessions_valid();
            let cooldown_valid = draft.cooldown_valid();

            Dialog::new("edit_agent", "Edit agent")
                .description("Config changes apply to new agent sessions.")
                .width(480.0)
                .show(ctx, &mut open, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(440.0)
                        .show(ui, |ui| {
                            form_field(ui, "Handle", |ui| {
                                ui.add(Input::new(&mut draft.handle).max_width(f32::INFINITY));
                            });

                            draft.render_fields(ui, "edit_agent", false);
                        });

                    dialog_footer(ui, |ui| {
                        if ui
                            .add(ShadcnButton::new("Cancel").variant(ButtonVariant::Outline))
                            .clicked()
                        {
                            close = true;
                        }
                        save = ui
                            .add_enabled(
                                !draft.handle.trim().is_empty()
                                    && max_sessions_valid
                                    && cooldown_valid,
                                ShadcnButton::new("Save"),
                            )
                            .clicked();
                    });
                });
            if save {
                self.runtime.send(ClientCommand::UpdateIdentity {
                    identity_id: draft.id.clone(),
                    request: Box::new(UpdateIdentityRequest {
                        handle: Some(draft.handle.clone()),
                        agent_config: Some(draft.to_agent_config(false)),
                    }),
                });
            }
            if save || close || !open {
                self.identity_edit = None;
            }
        }

        if let Some(identity) = &self.pending_delete_identity {
            let mut confirm = false;
            let mut open = true;
            let mut close = false;
            let title = format!("Delete @{}?", identity.handle);
            Dialog::new("confirm_delete_identity", &title)
                .description(
                    "This revokes the identity's token and removes it from the workspace. \
                     Existing messages and mentions are preserved.",
                )
                .width(400.0)
                .show(ctx, &mut open, |ui| {
                    dialog_footer(ui, |ui| {
                        if ui
                            .add(ShadcnButton::new("Cancel").variant(ButtonVariant::Outline))
                            .clicked()
                        {
                            close = true;
                        }
                        confirm = ui
                            .add(
                                ShadcnButton::new("Delete")
                                    .variant(ButtonVariant::Destructive)
                                    .icon(lucide::TRASH_2),
                            )
                            .clicked();
                    });
                });
            if confirm {
                if identity.kind == IdentityKind::Agent {
                    if let Some(token_name) = self
                        .state
                        .watcher
                        .token_name_for_identity(&identity.id)
                        .map(ToString::to_string)
                    {
                        if let Ok(path) = watch::default_config_path() {
                            if let Ok(true) =
                                watch::remove_watcher_token_from_config(&path, &token_name)
                            {
                                self.runtime.send(ClientCommand::ReloadWatcher {
                                    default_url: self.server_url.clone(),
                                    config_path: None,
                                });
                            }
                        }
                    }
                }
                self.runtime.send(ClientCommand::DeleteIdentity {
                    identity_id: identity.id.clone(),
                });
            }
            if confirm || close || !open {
                self.pending_delete_identity = None;
            }
        }

        if let Some(identity) = &self.pending_regenerate_token {
            let mut confirm = false;
            let mut open = true;
            let mut close = false;
            let title = format!("Regenerate token for @{}?", identity.handle);
            Dialog::new("confirm_regenerate_token", &title)
                .description(
                    "This immediately invalidates the current token and disconnects active \
                     sessions using it. You will be shown the new token once.",
                )
                .width(420.0)
                .show(ctx, &mut open, |ui| {
                    dialog_footer(ui, |ui| {
                        if ui
                            .add(ShadcnButton::new("Cancel").variant(ButtonVariant::Outline))
                            .clicked()
                        {
                            close = true;
                        }
                        confirm = ui
                            .add(
                                ShadcnButton::new("Regenerate")
                                    .variant(ButtonVariant::Destructive)
                                    .icon(lucide::REFRESH_CW),
                            )
                            .clicked();
                    });
                });
            if confirm {
                self.runtime.send(ClientCommand::RegenerateIdentityToken {
                    identity_id: identity.id.clone(),
                });
            }
            if confirm || close || !open {
                self.pending_regenerate_token = None;
            }
        }

        if let Some(regenerated) = &self.regenerated_token {
            let mut open = true;
            let mut close = false;
            let title = format!("New token for @{}", regenerated.identity.handle);
            Dialog::new("regenerated_token", &title)
                .description("Save this token now — the previous token is no longer valid.")
                .width(440.0)
                .show(ctx, &mut open, |ui| {
                    let palette = *ShadcnTheme::current(ui.ctx()).palette();
                    ui.horizontal(|ui| {
                        let mut tok = regenerated.token.clone();
                        ui.add(Input::new(&mut tok).max_width(300.0));
                        if ui
                            .add(
                                ShadcnButton::new("Copy")
                                    .variant(ButtonVariant::Outline)
                                    .size(ButtonSize::Sm)
                                    .icon(lucide::COPY),
                            )
                            .clicked()
                        {
                            ui.ctx().copy_text(regenerated.token.clone());
                        }
                    });
                    if let Some(ref note) = self.regenerated_watcher_note {
                        ui.add_space(6.0);
                        match note {
                            Ok(msg) => {
                                ui.colored_label(Color32::LIGHT_GREEN, msg);
                            }
                            Err(err) => {
                                ui.colored_label(palette.destructive, err);
                            }
                        }
                    }
                    dialog_footer(ui, |ui| {
                        if ui.add(ShadcnButton::new("Done")).clicked() {
                            close = true;
                        }
                    });
                });
            if close || !open {
                self.regenerated_token = None;
                self.regenerated_watcher_note = None;
            }
        }

        if let Some(channel) = &self.pending_delete_channel {
            let mut confirm = false;
            let mut open = true;
            let mut close = false;
            let title = format!("Delete #{}?", channel.name);
            Dialog::new("confirm_delete_channel", &title)
                .description("This permanently deletes the channel, its messages, and all threads.")
                .width(400.0)
                .show(ctx, &mut open, |ui| {
                    dialog_footer(ui, |ui| {
                        if ui
                            .add(ShadcnButton::new("Cancel").variant(ButtonVariant::Outline))
                            .clicked()
                        {
                            close = true;
                        }
                        confirm = ui
                            .add(
                                ShadcnButton::new("Delete")
                                    .variant(ButtonVariant::Destructive)
                                    .icon(lucide::TRASH_2),
                            )
                            .clicked();
                    });
                });
            if confirm {
                self.runtime.send(ClientCommand::DeleteChannel {
                    channel_id: channel.id.clone(),
                });
            }
            if confirm || close || !open {
                self.pending_delete_channel = None;
            }
        }

        if let Some(msg) = self.pending_delete_message.clone() {
            let mut open = true;
            let mut close = false;
            let mut confirmed = false;

            Dialog::new("confirm_delete_modal", "Delete message?")
                .width(400.0)
                .show(ctx, &mut open, |ui| {
                    let theme = ShadcnTheme::current(ui.ctx());
                    let palette = *theme.palette();
                    let radius = theme.radius_md().round().clamp(0.0, u8::MAX as f32) as u8;

                    let preview = if msg.body.chars().count() > 120 {
                        let truncated: String = msg.body.chars().take(120).collect();
                        format!("{truncated}...")
                    } else {
                        msg.body.clone()
                    };

                    egui::Frame::new()
                        .fill(palette.muted)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .corner_radius(CornerRadius::same(radius))
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.strong(format!("@{}", msg.author_handle));
                            ui.label(egui::RichText::new(preview).color(palette.muted_foreground));
                        });

                    ui.add_space(8.0);
                    if msg.reply_count > 0 {
                        ui.colored_label(
                            palette.destructive,
                            format!(
                                "This will also permanently delete {} {} in this thread.",
                                msg.reply_count,
                                if msg.reply_count == 1 {
                                    "reply"
                                } else {
                                    "replies"
                                }
                            ),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new("This action cannot be undone.")
                                .color(palette.muted_foreground),
                        );
                    }

                    dialog_footer(ui, |ui| {
                        if ui
                            .add(ShadcnButton::new("Cancel").variant(ButtonVariant::Outline))
                            .clicked()
                        {
                            close = true;
                        }
                        if ui
                            .add(
                                ShadcnButton::new("Delete")
                                    .variant(ButtonVariant::Destructive)
                                    .icon(lucide::TRASH_2),
                            )
                            .clicked()
                        {
                            confirmed = true;
                            close = true;
                        }
                    });
                });

            if confirmed {
                self.runtime
                    .send(ClientCommand::DeleteMessage { message_id: msg.id });
            }
            if close || !open {
                self.pending_delete_message = None;
            }
        }

        if let Some(error) = self.send_error.clone() {
            let mut open = true;
            let mut close = false;
            Dialog::new("message_send_error", "Message delivery error")
                .width(440.0)
                .show(ctx, &mut open, |ui| {
                    Alert::new()
                        .variant(AlertVariant::Destructive)
                        .icon(lucide::ALERT_CIRCLE)
                        .description(error)
                        .show(ui, |_| {});
                    dialog_footer(ui, |ui| {
                        if ui.add(ShadcnButton::new("OK")).clicked() {
                            close = true;
                        }
                    });
                });
            if close || !open {
                self.send_error = None;
            }
        }

        if self.show_watcher_modal {
            let mut open = true;
            let mut close = false;
            let watcher = self.state.watcher.clone();
            let cfg_label = watcher
                .config_path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "~/.config/relaypod/config.yaml".to_string());
            let desc = format!("Config: {cfg_label}");

            Dialog::new("watcher_modal", "Local Agent Watcher")
                .description(&desc)
                .width(540.0)
                .show(ctx, &mut open, |ui| {
                    let theme = ShadcnTheme::current(ui.ctx());
                    let palette = *theme.palette();
                    let radius = theme.radius_md().round().clamp(0.0, u8::MAX as f32) as u8;

                    ui.horizontal(|ui| {
                        if watcher.running {
                            if ui
                                .add(
                                    ShadcnButton::new("Stop")
                                        .variant(ButtonVariant::Destructive)
                                        .size(ButtonSize::Sm)
                                        .icon(lucide::SQUARE),
                                )
                                .clicked()
                            {
                                self.watcher_auto_start = false;
                                self.runtime.send(ClientCommand::StopWatcher);
                            }
                        } else if ui
                            .add(
                                ShadcnButton::new("Start")
                                    .size(ButtonSize::Sm)
                                    .icon(lucide::PLAY),
                            )
                            .clicked()
                        {
                            self.watcher_auto_start = true;
                            self.runtime.send(ClientCommand::StartWatcher {
                                default_url: self.server_url.clone(),
                                config_path: None,
                            });
                        }
                        if ui
                            .add(
                                ShadcnButton::new("Reload config")
                                    .variant(ButtonVariant::Outline)
                                    .size(ButtonSize::Sm)
                                    .icon(lucide::REFRESH_CW),
                            )
                            .clicked()
                        {
                            self.watcher_auto_start = true;
                            self.runtime.send(ClientCommand::ReloadWatcher {
                                default_url: self.server_url.clone(),
                                config_path: None,
                            });
                        }
                    });

                    if let Some(ref err) = watcher.last_error {
                        ui.add_space(6.0);
                        Alert::new()
                            .variant(AlertVariant::Destructive)
                            .icon(lucide::ALERT_CIRCLE)
                            .description(err.as_str())
                            .show(ui, |_| {});
                    }

                    ui.add_space(8.0);
                    ui.strong(format!("Watched Agents ({})", watcher.targets.len()));
                    ui.add_space(4.0);

                    if watcher.targets.is_empty() {
                        ui.label(
                            egui::RichText::new(
                                "No local agents are currently running. Click '+' next to IDENTITIES \
                                 to create an agent and watch it on this machine, or add entries under \
                                 watcher.agent_tokens in ~/.config/relaypod/config.yaml and click Reload config.",
                            )
                            .color(palette.muted_foreground),
                        );
                    } else {
                        egui::Frame::new()
                            .fill(palette.card)
                            .stroke(Stroke::new(1.0_f32, palette.border))
                            .corner_radius(CornerRadius::same(radius))
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                for target in &watcher.targets {
                                    ui.horizontal(|ui| {
                                        let (dot_color, pulse, phase_text, err_tooltip) =
                                            match &target.phase {
                                                TargetPhase::Connecting => {
                                                    (Color32::YELLOW, false, "Connecting...".into(), None)
                                                }
                                                TargetPhase::Connected => {
                                                    (Color32::LIGHT_GREEN, true, "Connected".into(), None)
                                                }
                                                TargetPhase::Working { channel } => (
                                                    Color32::from_rgb(96, 165, 250),
                                                    true,
                                                    format!("Working in #{channel}"),
                                                    None,
                                                ),
                                                TargetPhase::Blocked { channel } => (
                                                    Color32::from_rgb(248, 113, 113),
                                                    true,
                                                    format!("Blocked in #{channel}"),
                                                    Some("Waiting for approval/input in Herdr".into()),
                                                ),
                                                TargetPhase::Reconnecting => (
                                                    Color32::YELLOW,
                                                    false,
                                                    "Reconnecting...".into(),
                                                    None,
                                                ),
                                                TargetPhase::Error(msg) => (
                                                    palette.destructive,
                                                    false,
                                                    "Error".into(),
                                                    Some(msg.clone()),
                                                ),
                                            };
                                        draw_status_dot(ui, dot_color, pulse);

                                        let primary = match &target.handle {
                                            Some(h) => format!("@{h}"),
                                            None => target.token_name.clone(),
                                        };
                                        ui.strong(&primary);

                                        if target.handle.as_deref()
                                            != Some(target.token_name.as_str())
                                            && target.handle.is_some()
                                        {
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "(key: {})",
                                                    target.token_name
                                                ))
                                                .size(11.5)
                                                .color(palette.muted_foreground),
                                            );
                                        }

                                        let meta = match (&target.runner, &target.harness) {
                                            (Some(r), Some(h)) => format!("{r}/{h}"),
                                            (Some(r), None) => r.clone(),
                                            _ => String::new(),
                                        };
                                        if !meta.is_empty() {
                                            ui.add(
                                                Badge::new(meta).variant(BadgeVariant::Secondary),
                                            );
                                        }

                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                let lbl = ui.colored_label(dot_color, phase_text);
                                                if let Some(tip) = err_tooltip {
                                                    lbl.on_hover_text(tip);
                                                }
                                            },
                                        );
                                    });
                                }
                            });
                    }

                    ui.add_space(8.0);
                    egui::CollapsingHeader::new(format!(
                        "Recent Activity ({})",
                        watcher.recent_logs.len()
                    ))
                    .id_salt("watcher_recent_activity")
                    .default_open(!watcher.recent_logs.is_empty())
                    .show(ui, |ui| {
                        if watcher.recent_logs.is_empty() {
                            ui.label(
                                egui::RichText::new("No watcher activity yet.")
                                    .color(palette.muted_foreground),
                            );
                        } else {
                            egui::Frame::new()
                                .fill(palette.muted)
                                .stroke(Stroke::new(1.0_f32, palette.border))
                                .corner_radius(CornerRadius::same(radius))
                                .inner_margin(Margin::symmetric(8, 6))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    egui::ScrollArea::vertical()
                                        .id_salt("watcher_logs_scroll")
                                        .max_height(160.0)
                                        .stick_to_bottom(true)
                                        .show(ui, |ui| {
                                            for line in &watcher.recent_logs {
                                                ui.label(
                                                    egui::RichText::new(line)
                                                        .monospace()
                                                        .size(11.5),
                                                );
                                            }
                                        });
                                });
                        }
                    });

                    dialog_footer(ui, |ui| {
                        if ui
                            .add(ShadcnButton::new("Close").variant(ButtonVariant::Outline))
                            .clicked()
                        {
                            close = true;
                        }
                    });
                });
            if close || !open {
                self.show_watcher_modal = false;
            }
        }
    }
}

impl eframe::App for RelayPodApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.drain_events();

        let min_window_w = if !self.state.connected {
            420.0
        } else {
            const MIN_SIDEBAR_WIDTH: f32 = 180.0;
            const MIN_PANE_WIDTH: f32 = 300.0;
            let right_pane_w = if self.state.active_thread.is_some()
                || self.show_unread_drawer
                || self.search.open
            {
                MIN_PANE_WIDTH
            } else {
                0.0
            };
            MIN_SIDEBAR_WIDTH + MIN_PANE_WIDTH + right_pane_w
        };
        if (min_window_w - self.last_min_window_width).abs() > 0.5 {
            self.last_min_window_width = min_window_w;
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(
                min_window_w,
                360.0,
            )));
        }

        if !self.state.connected {
            self.render_connect_screen(ui);
            return;
        }

        // Global shortcut: Cmd+K (macOS) / Ctrl+K opens & focuses the search drawer.
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::K)) {
            self.show_unread_drawer = false;
            self.search.open_and_focus();
        }

        let theme = ShadcnTheme::current(&ctx);
        let palette = *theme.palette();
        let card_radius = theme.radius_lg().round().clamp(0.0, u8::MAX as f32) as u8;

        // Top bar
        egui::Panel::top("top_bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(ref tex) = self.logo_texture {
                    ui.add(
                        egui::Image::from_texture(tex)
                            .fit_to_exact_size(egui::vec2(20.0, 20.0))
                            .corner_radius(CornerRadius::same(4)),
                    );
                }
                ui.strong("RelayPod");
                if let Some(me) = &self.state.me {
                    ui.add(Badge::new(format!("@{}", me.handle)).variant(BadgeVariant::Secondary));
                }
                let (dot_label, color) = if self.state.ws_live {
                    ("Live", Color32::LIGHT_GREEN)
                } else {
                    ("Reconnecting", Color32::YELLOW)
                };
                draw_status_dot(ui, color, self.state.ws_live);
                ui.colored_label(color, dot_label);

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            ShadcnButton::new("Disconnect")
                                .variant(ButtonVariant::Outline)
                                .size(ButtonSize::Sm)
                                .icon(lucide::LOG_OUT),
                        )
                        .clicked()
                    {
                        self.last_created_identity = None;
                        self.last_created_watcher_note = None;
                        self.pending_regenerate_token = None;
                        self.regenerated_token = None;
                        self.regenerated_watcher_note = None;
                        self.show_watcher_modal = false;
                        self.show_unread_drawer = false;
                        self.search.reset_on_disconnect();
                        self.pending_thread_scroll_to = None;
                        self.pending_channel_scroll_to = None;
                        self.composers.clear();
                        self.send_error = None;
                        self.runtime.send(ClientCommand::Disconnect);
                    }

                    let is_dark = ui.visuals().dark_mode;
                    if ui
                        .add(
                            ShadcnButton::new("Toggle theme")
                                .variant(ButtonVariant::Ghost)
                                .size(ButtonSize::IconSm)
                                .icon(if is_dark { lucide::SUN } else { lucide::MOON }),
                        )
                        .on_hover_text(if is_dark {
                            "Switch to light mode"
                        } else {
                            "Switch to dark mode"
                        })
                        .clicked()
                    {
                        ctx.set_theme(if is_dark {
                            egui::Theme::Light
                        } else {
                            egui::Theme::Dark
                        });
                    }

                    let unread_label = format!("My Unread ({})", self.state.unread.len());
                    if ui
                        .add(
                            ShadcnButton::new(unread_label)
                                .variant(if self.show_unread_drawer {
                                    ButtonVariant::Secondary
                                } else {
                                    ButtonVariant::Ghost
                                })
                                .size(ButtonSize::Sm)
                                .icon(lucide::BELL),
                        )
                        .clicked()
                    {
                        self.show_unread_drawer = !self.show_unread_drawer;
                        if self.show_unread_drawer {
                            self.search.open = false;
                            self.runtime.send(ClientCommand::RefreshUnread);
                        }
                    }

                    let search_shortcut_hint = if cfg!(target_os = "macos") {
                        "Search messages (⌘K)"
                    } else {
                        "Search messages (Ctrl+K)"
                    };
                    if ui
                        .add(
                            ShadcnButton::new("Search")
                                .variant(if self.search.open {
                                    ButtonVariant::Secondary
                                } else {
                                    ButtonVariant::Ghost
                                })
                                .size(ButtonSize::Sm)
                                .icon(lucide::SEARCH),
                        )
                        .on_hover_text(search_shortcut_hint)
                        .clicked()
                    {
                        self.search.toggle();
                        if self.search.open {
                            self.show_unread_drawer = false;
                        }
                    }

                    let (watcher_label, watcher_color, watcher_pulse) =
                        watcher_pill_summary(&self.state.watcher);
                    if ui
                        .add(
                            ShadcnButton::new(watcher_label)
                                .variant(if self.show_watcher_modal {
                                    ButtonVariant::Secondary
                                } else {
                                    ButtonVariant::Outline
                                })
                                .size(ButtonSize::Sm),
                        )
                        .on_hover_text("Local agent watcher status & controls")
                        .clicked()
                    {
                        self.show_watcher_modal = !self.show_watcher_modal;
                    }
                    draw_status_dot(ui, watcher_color, watcher_pulse);
                });
            });
            if let Some(err) = self.state.status_error.clone() {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.colored_label(palette.destructive, err);
                    if ui
                        .add(
                            ShadcnButton::new("Dismiss")
                                .variant(ButtonVariant::Ghost)
                                .size(ButtonSize::IconXs)
                                .icon(lucide::X),
                        )
                        .on_hover_text("Dismiss")
                        .clicked()
                    {
                        self.state.status_error = None;
                    }
                });
            }
        });

        // Left sidebar: Channels + Identities
        egui::Panel::left("sidebar")
            .default_size(220.0)
            .min_size(180.0)
            .show(ui, |ui| {
                render_channel_search_box(ui, &mut self.channel_search);
                ui.add_space(6.0);

                let channels = self.state.channels.clone();
                let filtered = filter_channels(&channels, &self.channel_search);
                let is_searching = !self.channel_search.trim().is_empty();
                if !is_searching {
                    self.channels_section.clear_search_override();
                    self.archived_channels_section.clear_search_override();
                }
                let has_active_matches = !filtered.active.is_empty();
                let has_archived_matches = !filtered.archived.is_empty();
                let channels_open = self
                    .channels_section
                    .is_expanded(is_searching, has_active_matches);
                let archived_open = self
                    .archived_channels_section
                    .is_expanded(is_searching, has_archived_matches);

                egui::ScrollArea::vertical()
                    .id_salt("sidebar_channels_scroll")
                    .max_height((ui.available_height() * 0.6).max(120.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if render_collapsible_section_header(
                                ui,
                                "CHANNELS",
                                channels_open,
                                None,
                            ) {
                                self.channels_section
                                    .toggle(is_searching, has_active_matches);
                            }
                            if self.can_manage_channels() {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                ShadcnButton::new("New channel")
                                                    .variant(ButtonVariant::Ghost)
                                                    .size(ButtonSize::IconXs)
                                                    .icon(lucide::PLUS),
                                            )
                                            .on_hover_text("New channel")
                                            .clicked()
                                        {
                                            self.show_new_channel_modal = true;
                                        }
                                    },
                                );
                            }
                        });

                        if channels_open {
                            ui.scope(|ui| {
                                let spacing = ui.spacing_mut();
                                spacing.item_spacing.y = 3.0;
                                spacing.interact_size.y = 20.0;
                                spacing.button_padding.y = 2.0;
                                for channel in &filtered.active {
                                    self.render_channel_row(ui, channel);
                                }
                            });
                        }

                        if has_archived_matches {
                            ui.add_space(8.0);
                            if render_collapsible_section_header(
                                ui,
                                "ARCHIVED CHANNELS",
                                archived_open,
                                Some(filtered.archived.len()),
                            ) {
                                self.archived_channels_section
                                    .toggle(is_searching, has_archived_matches);
                            }
                            if archived_open {
                                ui.scope(|ui| {
                                    let spacing = ui.spacing_mut();
                                    spacing.item_spacing.y = 3.0;
                                    spacing.interact_size.y = 20.0;
                                    spacing.button_padding.y = 2.0;
                                    for channel in &filtered.archived {
                                        self.render_channel_row(ui, channel);
                                    }
                                });
                            }
                        }

                        if is_searching && !has_active_matches && !has_archived_matches {
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new("No matching channels")
                                    .size(12.0)
                                    .color(palette.muted_foreground),
                            );
                        }
                    });

                ui.add_space(12.0);
                ui.add(Separator::new());
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    ui.strong("IDENTITIES");
                    if self.can_manage_channels() {
                        let tooltip = if self.is_admin() {
                            "Register agent or human"
                        } else {
                            "Register agent"
                        };
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    ShadcnButton::new(tooltip)
                                        .variant(ButtonVariant::Ghost)
                                        .size(ButtonSize::IconXs)
                                        .icon(lucide::PLUS),
                                )
                                .on_hover_text(tooltip)
                                .clicked()
                            {
                                self.show_new_identity_modal = true;
                                self.new_identity_kind = IdentityKind::Agent;
                                self.new_identity_draft = AgentEditDraft::new_blank();
                                self.new_identity_watch_locally = true;
                                self.last_created_identity = None;
                                self.last_created_watcher_note = None;
                            }
                        });
                    }
                });

                let sidebar_identities = self.state.identities.clone();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let spacing = ui.spacing_mut();
                    spacing.item_spacing.y = 3.0;
                    spacing.interact_size.y = 20.0;
                    for id in &sidebar_identities {
                        let label = if id.unread_count > 0 {
                            format!("@{} ({})", id.handle, id.unread_count)
                        } else {
                            format!("@{}", id.handle)
                        };
                        ui.horizontal(|ui| {
                            draw_kind_badge(ui, id.kind);
                            let mut row = ui.add(
                                egui::Label::new(label)
                                    .selectable(false)
                                    .sense(egui::Sense::click()),
                            );
                            let mut tooltip_lines = id
                                .agent_config
                                .as_ref()
                                .map(format_agent_config_tooltip)
                                .filter(|s| !s.is_empty())
                                .into_iter()
                                .collect::<Vec<_>>();
                            if let Some(token_key) =
                                self.state.watcher.token_name_for_identity(&id.id)
                            {
                                tooltip_lines
                                    .push(format!("Watched locally (config key: {token_key})"));
                            }
                            if !tooltip_lines.is_empty() {
                                row = row.on_hover_text(tooltip_lines.join("\n"));
                            }
                            let can_edit = self.can_rename_identity(id);
                            let can_regen = self.can_regenerate_token(id);
                            let can_delete = self.can_delete_identity(id);
                            if can_edit || can_regen || can_delete {
                                row.context_menu(|ui| {
                                    if can_edit
                                        && ui
                                            .add(
                                                ShadcnButton::new("Edit agent")
                                                    .variant(ButtonVariant::Ghost)
                                                    .size(ButtonSize::Sm),
                                            )
                                            .clicked()
                                    {
                                        self.identity_edit =
                                            Some(AgentEditDraft::from_identity(id));
                                        ui.close();
                                    }
                                    if can_regen
                                        && ui
                                            .add(
                                                ShadcnButton::new("Regenerate token")
                                                    .variant(ButtonVariant::Ghost)
                                                    .size(ButtonSize::Sm),
                                            )
                                            .clicked()
                                    {
                                        self.pending_regenerate_token = Some(id.clone());
                                        ui.close();
                                    }
                                    if can_delete {
                                        let label = match id.kind {
                                            IdentityKind::Agent => "Delete agent",
                                            IdentityKind::Human => "Delete human",
                                        };
                                        if ui
                                            .add(
                                                ShadcnButton::new(label)
                                                    .variant(ButtonVariant::Destructive)
                                                    .size(ButtonSize::Sm),
                                            )
                                            .clicked()
                                        {
                                            self.pending_delete_identity = Some(id.clone());
                                            ui.close();
                                        }
                                    }
                                });
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    draw_presence_dot(ui, id.online);
                                },
                            );
                        });
                    }
                });
            });

        // Right panel: Search results, unread queue, or active thread
        let current_right_pane = if self.search.open {
            RightPaneKind::Search
        } else if self.show_unread_drawer {
            RightPaneKind::Unread
        } else if self.state.active_thread.is_some() {
            RightPaneKind::Thread
        } else {
            RightPaneKind::None
        };
        if current_right_pane != self.last_right_pane_kind {
            if current_right_pane != RightPaneKind::None {
                self.right_panel_open_seq = self.right_panel_open_seq.wrapping_add(1);
            }
            self.last_right_pane_kind = current_right_pane;
        }

        if self.search.open {
            let now = Instant::now();
            right_drawer_panel(ui, self.right_panel_open_seq).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong("Search Messages");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    ShadcnButton::new("Close")
                                        .variant(ButtonVariant::Ghost)
                                        .size(ButtonSize::IconXs)
                                        .icon(lucide::X),
                                )
                                .on_hover_text("Close")
                                .clicked()
                            {
                                self.search.open = false;
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.add(Separator::new());
                    ui.add_space(6.0);

                    let mut force_search = false;
                    let mut input_changed = false;
                    let mut close_search = false;
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !self.search.query.is_empty()
                                && ui
                                    .add(
                                        ShadcnButton::new("Clear")
                                            .variant(ButtonVariant::Ghost)
                                            .size(ButtonSize::IconXs)
                                            .icon(lucide::X),
                                    )
                                    .on_hover_text("Clear search")
                                    .clicked()
                            {
                                self.search.clear();
                                self.search.focus_input = true;
                            }

                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.search.query)
                                    .id_salt("global_message_search_input")
                                    .hint_text("Search across channels & threads...")
                                    .desired_width(ui.available_width()),
                            );
                            if self.search.focus_input {
                                resp.request_focus();
                                self.search.focus_input = false;
                            }
                            if resp.changed() {
                                input_changed = true;
                            }
                            if resp.has_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                            {
                                force_search = true;
                            }
                            if (resp.has_focus() || resp.lost_focus())
                                && ui.input(|i| i.key_pressed(egui::Key::Escape))
                            {
                                if self.search.query.is_empty() {
                                    close_search = true;
                                } else {
                                    self.search.clear();
                                }
                            }
                        });
                    });

                    if close_search {
                        self.search.open = false;
                    }
                    if input_changed {
                        self.search.mark_dirty(now);
                    }

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(Checkbox::new(&mut self.search.include_archived))
                            .changed()
                            && !self.search.query.trim().is_empty()
                        {
                            force_search = true;
                        }
                        ui.add(ShadcnLabel::new("Include archived channels"));
                    });

                    if let Some(cmd) = self.search.poll_command(now, force_search) {
                        self.runtime.send(cmd);
                    } else if let Some(remaining) = self.search.debounce_remaining(now) {
                        ctx.request_repaint_after(remaining);
                    }

                    ui.add_space(6.0);
                    ui.add(Separator::new());
                    ui.add_space(6.0);

                    if let Some(err) = self.search.error.clone() {
                        ui.colored_label(palette.destructive, err);
                        ui.add_space(6.0);
                    }

                    if self.search.query.trim().is_empty() {
                        ui.label(
                            egui::RichText::new(
                                "Enter keywords or a phrase to search across active and archived channels.",
                            )
                            .color(palette.muted_foreground),
                        );
                    } else if self.search.is_searching() && self.search.hits.is_empty() {
                        ui.label(
                            egui::RichText::new("Searching...").color(palette.muted_foreground),
                        );
                    } else if self.search.hits.is_empty() {
                        ui.label(
                            egui::RichText::new("No matching messages.")
                                .color(palette.muted_foreground),
                        );
                    } else {
                        let count_label = if self.search.hits.len() == 1 {
                            "1 match".to_string()
                        } else {
                            format!("{} matches", self.search.hits.len())
                        };
                        let status = if self.search.is_searching() {
                            format!("{count_label} (updating...)")
                        } else {
                            count_label
                        };
                        ui.label(
                            egui::RichText::new(status)
                                .small()
                                .color(palette.muted_foreground),
                        );
                        ui.add_space(4.0);

                        let hits = self.search.hits.clone();
                        egui::ScrollArea::vertical()
                            .id_salt("search_results_scroll")
                            .show(ui, |ui| {
                                for hit in hits {
                                    egui::Frame::new()
                                        .fill(palette.card)
                                        .stroke(Stroke::new(1.0_f32, palette.border))
                                        .corner_radius(CornerRadius::same(card_radius))
                                        .inner_margin(10.0)
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal_wrapped(|ui| {
                                                ui.add(
                                                    Badge::new(format!("#{}", hit.channel_name))
                                                        .variant(BadgeVariant::Secondary),
                                                );
                                                if hit.channel_archived {
                                                    ui.add(
                                                        Badge::new("archived")
                                                            .variant(BadgeVariant::Outline),
                                                    );
                                                }
                                                ui.label(
                                                    egui::RichText::new(format!(
                                                        "by @{}",
                                                        hit.author_handle
                                                    ))
                                                    .color(palette.muted_foreground),
                                                );
                                            });
                                            ui.add_space(4.0);
                                            markdown::render_markdown(ui, &hit.snippet);
                                            ui.add_space(6.0);
                                            ui.horizontal(|ui| {
                                                if ui
                                                    .add(
                                                        ShadcnButton::new("Open thread")
                                                            .variant(ButtonVariant::Outline)
                                                            .size(ButtonSize::Xs),
                                                    )
                                                    .clicked()
                                                {
                                                    self.pending_channel_scroll_to = Some((
                                                        hit.channel_id.clone(),
                                                        hit.thread_id.clone(),
                                                    ));
                                                    if self.state.selected_channel_id.as_deref()
                                                        != Some(hit.channel_id.as_str())
                                                    {
                                                        let cmd = self
                                                            .state
                                                            .select_channel(hit.channel_id.clone());
                                                        self.runtime.send(cmd);
                                                    }
                                                    self.open_thread_in_right_pane(
                                                        hit.thread_id.clone(),
                                                        Some(hit.message_id.clone()),
                                                    );
                                                }
                                            });
                                        });
                                    ui.add_space(6.0);
                                }
                            });
                    }
                });
        } else if self.show_unread_drawer {
            right_drawer_panel(ui, self.right_panel_open_seq).show(ui, |ui| {
                let items = self.state.unread.clone();
                ui.horizontal(|ui| {
                    ui.strong("Unread Queue");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                ShadcnButton::new("Close")
                                    .variant(ButtonVariant::Ghost)
                                    .size(ButtonSize::IconXs)
                                    .icon(lucide::X),
                            )
                            .on_hover_text("Close")
                            .clicked()
                        {
                            self.show_unread_drawer = false;
                        }
                        if !items.is_empty()
                            && ui
                                .add(
                                    ShadcnButton::new("Ack All")
                                        .variant(ButtonVariant::Outline)
                                        .size(ButtonSize::Xs)
                                        .icon(lucide::CHECK),
                                )
                                .clicked()
                        {
                            for item in &items {
                                self.runtime.send(ClientCommand::AckUnread {
                                    unread_id: item.id.clone(),
                                });
                            }
                        }
                    });
                });
                ui.add_space(4.0);
                ui.add(Separator::new());
                ui.add_space(6.0);

                if items.is_empty() {
                    ui.label(egui::RichText::new("All caught up!").color(palette.muted_foreground));
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for item in items {
                        egui::Frame::new()
                            .fill(palette.card)
                            .stroke(Stroke::new(1.0_f32, palette.border))
                            .corner_radius(CornerRadius::same(card_radius))
                            .inner_margin(10.0)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.add(
                                        Badge::new(format!("#{}", item.channel_name))
                                            .variant(BadgeVariant::Secondary),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!("by @{}", item.author_handle))
                                            .color(palette.muted_foreground),
                                    );
                                });
                                ui.add_space(4.0);
                                markdown::render_markdown(ui, &item.body);
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    if ui
                                        .add(
                                            ShadcnButton::new("Open thread")
                                                .variant(ButtonVariant::Outline)
                                                .size(ButtonSize::Xs),
                                        )
                                        .clicked()
                                    {
                                        let target = item
                                            .parent_id
                                            .clone()
                                            .unwrap_or(item.message_id.clone());
                                        self.open_thread_in_right_pane(
                                            target,
                                            Some(item.message_id.clone()),
                                        );
                                    }
                                    if ui
                                        .add(
                                            ShadcnButton::new("Ack")
                                                .variant(ButtonVariant::Secondary)
                                                .size(ButtonSize::Xs),
                                        )
                                        .clicked()
                                    {
                                        self.runtime.send(ClientCommand::AckUnread {
                                            unread_id: item.id.clone(),
                                        });
                                    }
                                });
                            });
                        ui.add_space(6.0);
                    }
                });
            });
        } else if let Some(thread) = self.state.active_thread.clone() {
            let my_id = self.state.me.as_ref().map(|m| m.id.clone());
            let my_handle = self.state.me.as_ref().map(|m| m.handle.clone());
            let composer_target = ComposerTarget {
                channel_id: thread.parent.channel_id.clone(),
                parent_id: Some(thread.parent.id.clone()),
            };
            let prefill = last_mentioned_handle_in_thread(
                &thread,
                &self.state.identities,
                my_handle.as_deref(),
            )
            .map(|h| format!("@{h} "))
            .unwrap_or_default();
            self.composers
                .ensure_thread_draft(&composer_target, prefill);
            right_drawer_panel(ui, self.right_panel_open_seq).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("Thread");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                ShadcnButton::new("Close")
                                    .variant(ButtonVariant::Ghost)
                                    .size(ButtonSize::IconXs)
                                    .icon(lucide::X),
                            )
                            .on_hover_text("Close thread")
                            .clicked()
                        {
                            self.state.active_thread = None;
                        }
                    });
                });
                ui.add_space(4.0);
                ui.add(Separator::new());

                let identities = self.state.identities.clone();
                egui::Panel::bottom("thread_composer")
                    .frame(egui::Frame::new().inner_margin(Margin {
                        left: 4,
                        right: 4,
                        top: 8,
                        bottom: 4,
                    }))
                    .show(ui, |ui| {
                        if !self
                            .state
                            .channels
                            .iter()
                            .any(|ch| ch.id == thread.parent.channel_id && !ch.archived)
                        {
                            ui.label(
                                egui::RichText::new("This channel is archived.")
                                    .color(palette.muted_foreground),
                            );
                            return;
                        }
                        if render_draft_composer(
                            ui,
                            "thread_composer_input",
                            self.composers.draft(&composer_target),
                            &mut self.thread_mention,
                            "Reply in thread... (@ to mention, Ctrl+Enter or Shift+Enter for newline)",
                            &identities,
                        ) {
                            let body = self.composers.draft(&composer_target).text.clone();
                            let next_prefill = last_mentioned_handle_in_text(
                                &body,
                                &identities,
                                my_handle.as_deref(),
                            )
                            .or_else(|| {
                                last_mentioned_handle_in_thread(
                                    &thread,
                                    &identities,
                                    my_handle.as_deref(),
                                )
                            });
                            let success_text =
                                next_prefill.map(|h| format!("@{h} ")).unwrap_or_default();
                            if let Some(command) =
                                self.composers.submit(&composer_target, success_text)
                            {
                                self.runtime.send(command);
                            }
                        }
                    });

                let scroll_target_in_thread = self
                    .pending_thread_scroll_to
                    .as_deref()
                    .is_some_and(|target| {
                        thread.parent.id == target
                            || thread.replies.iter().any(|r| r.id == target)
                    });
                let mut scrolled_thread_target = false;

                egui::ScrollArea::vertical()
                    .id_salt("thread_messages_scroll")
                    .stick_to_bottom(!scroll_target_in_thread)
                    .show(ui, |ui| {
                        egui::Frame::new()
                            .inner_margin(message_scroll_content_margin(ui))
                            .show(ui, |ui| {
                                ui.add_space(4.0);
                                let parent_is_me =
                                    my_id.as_deref() == Some(thread.parent.author_id.as_str());
                                let parent_unread_ids: Vec<String> = self
                                    .state
                                    .unread
                                    .iter()
                                    .filter(|u| u.message_id == thread.parent.id)
                                    .map(|u| u.id.clone())
                                    .collect();
                                let parent_scope = ui.scope(|ui| {
                                    render_thread_bubble(
                                        ui,
                                        &thread.parent,
                                        parent_is_me,
                                        !parent_unread_ids.is_empty(),
                                    )
                                });
                                if self.pending_thread_scroll_to.as_deref()
                                    == Some(thread.parent.id.as_str())
                                {
                                    parent_scope
                                        .response
                                        .scroll_to_me(Some(egui::Align::Center));
                                    scrolled_thread_target = true;
                                }
                                match parent_scope.inner {
                                    ThreadBubbleAction::Ack => {
                                        for unread_id in parent_unread_ids {
                                            self.runtime
                                                .send(ClientCommand::AckUnread { unread_id });
                                        }
                                    }
                                    ThreadBubbleAction::Unack => {
                                        self.runtime.send(ClientCommand::UnackMessage {
                                            message_id: thread.parent.id.clone(),
                                        });
                                    }
                                    ThreadBubbleAction::None => {}
                                }

                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.add(egui::Label::new(
                                        egui::RichText::new(format!(
                                            "{} {}",
                                            thread.replies.len(),
                                            if thread.replies.len() == 1 {
                                                "reply"
                                            } else {
                                                "replies"
                                            }
                                        ))
                                        .size(11.5)
                                        .color(palette.muted_foreground),
                                    ));
                                    ui.add(Separator::new());
                                });
                                ui.add_space(6.0);

                                for reply in &thread.replies {
                                    let is_me =
                                        my_id.as_deref() == Some(reply.author_id.as_str());
                                    let reply_unread_ids: Vec<String> = self
                                        .state
                                        .unread
                                        .iter()
                                        .filter(|u| u.message_id == reply.id)
                                        .map(|u| u.id.clone())
                                        .collect();
                                    let reply_scope = ui.scope(|ui| {
                                        render_thread_bubble(
                                            ui,
                                            reply,
                                            is_me,
                                            !reply_unread_ids.is_empty(),
                                        )
                                    });
                                    if self.pending_thread_scroll_to.as_deref()
                                        == Some(reply.id.as_str())
                                    {
                                        reply_scope
                                            .response
                                            .scroll_to_me(Some(egui::Align::Center));
                                        scrolled_thread_target = true;
                                    }
                                    match reply_scope.inner {
                                        ThreadBubbleAction::Ack => {
                                            for unread_id in reply_unread_ids {
                                                self.runtime
                                                    .send(ClientCommand::AckUnread { unread_id });
                                            }
                                        }
                                        ThreadBubbleAction::Unack => {
                                            self.runtime.send(ClientCommand::UnackMessage {
                                                message_id: reply.id.clone(),
                                            });
                                        }
                                        ThreadBubbleAction::None => {}
                                    }
                                    ui.add_space(8.0);
                                }

                                let thread_workers: Vec<ActiveWorker> = self
                                    .state
                                    .workers_for_thread(&thread.parent.channel_id, &thread.parent.id)
                                    .into_iter()
                                    .cloned()
                                    .collect();
                                if !thread_workers.is_empty() {
                                    if let Some(banner_action) = render_activity_banners(
                                        ui,
                                        &thread_workers,
                                        &self.state.pending_approvals,
                                        true,
                                        &self.state.watcher,
                                    ) {
                                        match banner_action {
                                            ActivityBannerAction::FocusHerdrPane(pane_id) => {
                                                self.runtime
                                                    .send(ClientCommand::FocusHerdrPane { pane_id });
                                            }
                                            ActivityBannerAction::ResolveApproval {
                                                request_id,
                                                decision,
                                            } => {
                                                self.runtime.send(ClientCommand::ResolveApproval {
                                                    request_id,
                                                    decision,
                                                });
                                            }
                                        }
                                    }
                                    ui.add_space(6.0);
                                }
                            });
                    });
                if scrolled_thread_target {
                    self.pending_thread_scroll_to = None;
                }
            });
        }

        // Center panel: Channel feed + composer
        egui::CentralPanel::default().show(ui, |ui| {
            if let Some(ch) = self.state.active_channel().cloned() {
                let archived = ch.archived;
                ui.horizontal(|ui| {
                    ui.heading(format!("# {}", ch.name));
                    if !ch.description.trim().is_empty() {
                        let inline_desc = format_inline_channel_description(&ch.description);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(inline_desc).color(palette.muted_foreground),
                            )
                            .truncate(),
                        )
                        .on_hover_text(&ch.description);
                    }
                });
                ui.add_space(4.0);
                ui.add(Separator::new());

                let identities = self.state.identities.clone();
                egui::Panel::bottom("channel_composer")
                    .frame(egui::Frame::new().inner_margin(Margin {
                        left: 4,
                        right: 4,
                        top: 8,
                        bottom: 4,
                    }))
                    .show(ui, |ui| {
                        if archived {
                            ui.label(
                                egui::RichText::new("This channel is archived.")
                                    .color(palette.muted_foreground),
                            );
                            return;
                        }
                        let hint = format!(
                            "Message #{} (@ to mention, Ctrl+Enter or Shift+Enter for newline)",
                            ch.name
                        );
                        let composer_target = ComposerTarget {
                            channel_id: ch.id.clone(),
                            parent_id: None,
                        };
                        if render_draft_composer(
                            ui,
                            "channel_composer_input",
                            self.composers.draft(&composer_target),
                            &mut self.channel_mention,
                            &hint,
                            &identities,
                        ) {
                            if let Some(command) =
                                self.composers.submit(&composer_target, String::new())
                            {
                                self.runtime.send(command);
                            }
                        }
                    });

                let msgs = self.state.messages.clone();
                if msgs.is_empty() {
                    ui.centered_and_justified(|ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "No messages in #{} yet. Say hi or @mention an agent below.",
                                ch.name
                            ))
                            .color(palette.muted_foreground),
                        );
                    });
                } else {
                    let channel_scroll_target = self
                        .pending_channel_scroll_to
                        .as_ref()
                        .filter(|(ch_id, _)| *ch_id == ch.id)
                        .map(|(_, msg_id)| msg_id.clone());
                    let channel_target_loaded = channel_scroll_target
                        .as_deref()
                        .is_some_and(|target| msgs.iter().any(|m| m.id == target));
                    if channel_scroll_target.is_some() && !channel_target_loaded {
                        self.pending_channel_scroll_to = None;
                    }
                    let mut scrolled_channel_target = false;

                    egui::ScrollArea::vertical()
                        .id_salt("channel_messages_scroll")
                        .stick_to_bottom(!channel_target_loaded)
                        .show(ui, |ui| {
                            egui::Frame::new()
                                .inner_margin(message_scroll_content_margin(ui))
                                .show(ui, |ui| {
                                    ui.add_space(4.0);
                                    for msg in msgs {
                                        let workers: Vec<ActiveWorker> = self
                                            .state
                                            .workers_for_thread(&msg.channel_id, &msg.id)
                                            .into_iter()
                                            .cloned()
                                            .collect();
                                        let mut self_unacked = false;
                                        let thread_unread_ids: Vec<String> = self
                                            .state
                                            .unread
                                            .iter()
                                            .filter(|u| {
                                                if u.message_id == msg.id {
                                                    self_unacked = true;
                                                    true
                                                } else {
                                                    u.parent_id.as_deref() == Some(msg.id.as_str())
                                                }
                                            })
                                            .map(|u| u.id.clone())
                                            .collect();
                                        let can_delete = !archived && self.can_delete_message(&msg);
                                        let card_scope = ui.scope(|ui| {
                                            render_message_card(
                                                ui,
                                                &msg,
                                                can_delete,
                                                &workers,
                                                &self.state.pending_approvals,
                                                CardUnreadState {
                                                    self_unacked,
                                                    thread_unread_count: thread_unread_ids.len(),
                                                },
                                                &self.state.watcher,
                                            )
                                        });
                                        if channel_scroll_target.as_deref() == Some(msg.id.as_str())
                                        {
                                            card_scope
                                                .response
                                                .scroll_to_me(Some(egui::Align::Center));
                                            scrolled_channel_target = true;
                                        }
                                        let action = card_scope.inner;
                                        match action {
                                            MessageCardAction::OpenThread => {
                                                self.open_thread_in_right_pane(
                                                    msg.id.clone(),
                                                    None,
                                                );
                                            }
                                            MessageCardAction::AckThread => {
                                                for unread_id in thread_unread_ids {
                                                    self.runtime.send(ClientCommand::AckUnread {
                                                        unread_id,
                                                    });
                                                }
                                            }
                                            MessageCardAction::UnackMessage => {
                                                self.runtime.send(ClientCommand::UnackMessage {
                                                    message_id: msg.id.clone(),
                                                });
                                            }
                                            MessageCardAction::Delete => {
                                                self.pending_delete_message = Some(msg.clone());
                                            }
                                            MessageCardAction::FocusHerdrPane(pane_id) => {
                                                self.runtime.send(ClientCommand::FocusHerdrPane {
                                                    pane_id,
                                                });
                                            }
                                            MessageCardAction::ResolveApproval {
                                                request_id,
                                                decision,
                                            } => {
                                                self.runtime.send(ClientCommand::ResolveApproval {
                                                    request_id,
                                                    decision,
                                                });
                                            }
                                            MessageCardAction::None => {}
                                        }
                                        ui.add_space(6.0);
                                    }
                                });
                        });
                    if scrolled_channel_target {
                        self.pending_channel_scroll_to = None;
                    }
                }
            } else {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        egui::RichText::new("Select a channel from the sidebar.")
                            .color(palette.muted_foreground),
                    );
                });
            }
        });

        self.render_modals(&ctx);
    }
}

fn format_agent_config_tooltip(cfg: &AgentConfig) -> String {
    let mut lines = Vec::new();
    if let Some(ref r) = cfg.runner {
        lines.push(format!("Runner: {r}"));
    }
    if let Some(ref h) = cfg.harness {
        lines.push(format!("Harness: {h}"));
    }
    if let Some(ref m) = cfg.model {
        lines.push(format!("Model: {m}"));
    }
    if let Some(e) = cfg.effort {
        lines.push(format!("Effort: {e}"));
    }
    if let Some(p) = cfg.permission_level {
        let label = match p {
            PermissionLevel::Ask => "ask",
            PermissionLevel::AutoEdit => "auto-edit",
            PermissionLevel::FullAuto => "full-auto",
        };
        lines.push(format!("Permissions: {label}"));
    }
    if let Some(ref d) = cfg.description {
        lines.push(format!("Role: {d}"));
    }
    if let Some(ref a) = cfg.args {
        lines.push(format!("Args: {a}"));
    }
    if let Some(c) = cfg.cooldown_secs.filter(|&n| n > 0) {
        lines.push(format!("Cooldown: {c}s"));
    }
    lines.join("\n")
}

fn watcher_pill_summary(snapshot: &watch::WatcherSnapshot) -> (String, Color32, bool) {
    if snapshot.last_error.is_some() {
        return ("Watcher (err)".to_string(), Color32::LIGHT_RED, false);
    }
    if !snapshot.running || snapshot.targets.is_empty() {
        return ("Watcher: Off".to_string(), Color32::from_gray(145), false);
    }
    let total = snapshot.targets.len();
    let connected = snapshot.connected_count();
    let working = snapshot.working_count();
    let blocked = snapshot.blocked_count();
    let errors = snapshot.error_count();

    if errors > 0 {
        (
            format!("Watcher ({connected}/{total})"),
            Color32::LIGHT_RED,
            false,
        )
    } else if connected < total {
        (
            format!("Watcher ({connected}/{total} • reconnecting)"),
            Color32::YELLOW,
            false,
        )
    } else if blocked > 0 {
        (
            format!("Watcher ({total} • blocked)"),
            Color32::from_rgb(248, 113, 113),
            true,
        )
    } else if working > 0 {
        (
            format!("Watcher ({total} • working)"),
            Color32::from_rgb(96, 165, 250),
            true,
        )
    } else if connected == total {
        (format!("Watcher ({total})"), Color32::LIGHT_GREEN, true)
    } else {
        (
            format!("Watcher ({connected}/{total})"),
            Color32::YELLOW,
            false,
        )
    }
}

fn is_non_loopback_http(url: &str) -> bool {
    let trimmed = url.trim();
    let Some(rest) = trimmed.strip_prefix("http://") else {
        return false;
    };
    let host_port = rest.split('/').next().unwrap_or("");
    let host = if let Some(bracketed) = host_port.strip_prefix('[') {
        bracketed.split(']').next().unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    !host.is_empty() && !matches!(host, "localhost" | "127.0.0.1" | "::1")
}

fn configure_style(ctx: &egui::Context) {
    ShadcnTheme::vega().apply(ctx);
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ActiveMention {
    start_char: usize,
    end_char: usize,
    query: String,
}

fn find_active_mention(text: &str, cursor_char: usize) -> Option<ActiveMention> {
    let chars: Vec<char> = text.chars().collect();
    let end = cursor_char.min(chars.len());
    let mut i = end;

    while i > 0 {
        let ch = chars[i - 1];
        if ch == '@' {
            let start = i - 1;
            let prev_ok = start == 0
                || !(chars[start - 1].is_ascii_alphanumeric()
                    || chars[start - 1] == '_'
                    || chars[start - 1] == '-');
            if prev_ok {
                let query: String = chars[start + 1..end].iter().collect();
                return Some(ActiveMention {
                    start_char: start,
                    end_char: end,
                    query,
                });
            }
            return None;
        }
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            i -= 1;
        } else {
            return None;
        }
    }
    None
}

fn last_mentioned_handle_in_text(
    text: &str,
    identities: &[Identity],
    exclude_handle: Option<&str>,
) -> Option<String> {
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut last: Option<String> = None;

    while i < bytes.len() {
        if bytes[i] == b'@' {
            let prev_ok = i == 0
                || !(bytes[i - 1].is_ascii_alphanumeric()
                    || bytes[i - 1] == b'_'
                    || bytes[i - 1] == b'-');
            if prev_ok {
                let start = i + 1;
                let mut end = start;
                while end < bytes.len()
                    && (bytes[end].is_ascii_alphanumeric()
                        || bytes[end] == b'_'
                        || bytes[end] == b'-')
                {
                    end += 1;
                }
                if end > start {
                    let candidate = &text[start..end];
                    let is_self =
                        exclude_handle.is_some_and(|me| me.eq_ignore_ascii_case(candidate));
                    if !is_self {
                        if let Some(id) = identities
                            .iter()
                            .find(|id| id.handle.eq_ignore_ascii_case(candidate))
                        {
                            last = Some(id.handle.clone());
                        }
                    }
                    i = end;
                    continue;
                }
            }
        }
        i += 1;
    }

    last
}

fn last_mentioned_handle_in_thread(
    thread: &relaypod_core::ThreadView,
    identities: &[Identity],
    exclude_handle: Option<&str>,
) -> Option<String> {
    for msg in thread
        .replies
        .iter()
        .rev()
        .chain(std::iter::once(&thread.parent))
    {
        if let Some(handle) = last_mentioned_handle_in_text(&msg.body, identities, exclude_handle) {
            return Some(handle);
        }
    }
    None
}

fn filter_identities<'a>(identities: &'a [Identity], query: &str) -> Vec<&'a Identity> {
    let q = query.to_lowercase();
    let mut prefix_matches = Vec::new();
    let mut contains_matches = Vec::new();

    for id in identities {
        let h = id.handle.to_lowercase();
        if q.is_empty() || h.starts_with(&q) {
            prefix_matches.push(id);
        } else if h.contains(&q) {
            contains_matches.push(id);
        }
    }

    prefix_matches.extend(contains_matches);
    prefix_matches
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RightPaneKind {
    None,
    Search,
    Unread,
    Thread,
}

fn right_drawer_panel(ui: &egui::Ui, open_seq: u64) -> egui::Panel {
    const MIN_PANE_WIDTH: f32 = 300.0;
    let available_w = ui.available_width();
    let min_w = MIN_PANE_WIDTH.min((available_w * 0.5).max(160.0));
    let max_w = (available_w - MIN_PANE_WIDTH)
        .min(available_w * 0.75)
        .max(min_w);
    let default_w = (available_w * 0.5).clamp(min_w, max_w);
    egui::Panel::right(egui::Id::unique(("right_drawer_panel", open_seq)))
        .frame(egui::Frame::side_top_panel(ui.style()).inner_margin(Margin::symmetric(12, 8)))
        .default_size(default_w)
        .min_size(min_w)
        .max_size(max_w)
}

const SEARCH_DEBOUNCE: Duration = Duration::from_millis(250);

struct MessageSearchState {
    open: bool,
    focus_input: bool,
    query: String,
    include_archived: bool,
    next_request_id: u64,
    in_flight_request_id: Option<u64>,
    pending_since: Option<Instant>,
    last_executed: Option<(String, bool)>,
    hits: Vec<SearchHit>,
    error: Option<String>,
}

impl Default for MessageSearchState {
    fn default() -> Self {
        Self {
            open: false,
            focus_input: false,
            query: String::new(),
            include_archived: true,
            next_request_id: 1,
            in_flight_request_id: None,
            pending_since: None,
            last_executed: None,
            hits: Vec::new(),
            error: None,
        }
    }
}

impl MessageSearchState {
    fn open_and_focus(&mut self) {
        self.open = true;
        self.focus_input = true;
    }

    fn toggle(&mut self) {
        if self.open {
            self.open = false;
        } else {
            self.open_and_focus();
        }
    }

    fn is_searching(&self) -> bool {
        self.in_flight_request_id.is_some() || self.pending_since.is_some()
    }

    fn mark_dirty(&mut self, now: Instant) {
        if self.query.trim().is_empty() {
            self.hits.clear();
            self.error = None;
            self.in_flight_request_id = None;
            self.pending_since = None;
            self.last_executed = None;
        } else {
            self.pending_since = Some(now);
        }
    }

    fn debounce_remaining(&self, now: Instant) -> Option<Duration> {
        let since = self.pending_since?;
        Some(SEARCH_DEBOUNCE.saturating_sub(now.duration_since(since)))
    }

    fn poll_command(&mut self, now: Instant, force: bool) -> Option<ClientCommand> {
        let trimmed = self.query.trim();
        if trimmed.is_empty() {
            return None;
        }
        let debounce_elapsed = self
            .pending_since
            .is_some_and(|since| now.duration_since(since) >= SEARCH_DEBOUNCE);
        if !force && !debounce_elapsed {
            return None;
        }

        let trimmed = trimmed.to_string();
        if !force && self.last_executed.as_ref() == Some(&(trimmed.clone(), self.include_archived))
        {
            self.pending_since = None;
            return None;
        }

        self.pending_since = None;
        let request_id = self.next_request_id;
        self.next_request_id += 1;
        self.in_flight_request_id = Some(request_id);
        self.error = None;
        self.last_executed = Some((trimmed.clone(), self.include_archived));

        Some(ClientCommand::SearchMessages {
            request_id,
            query: SearchMessagesQuery {
                query: trimmed,
                channel: None,
                author: None,
                include_archived: self.include_archived,
                limit: DEFAULT_SEARCH_LIMIT,
            },
        })
    }

    fn apply_result(&mut self, request_id: u64, result: Result<Vec<SearchHit>, String>) {
        if self.in_flight_request_id != Some(request_id) {
            return;
        }
        self.in_flight_request_id = None;
        match result {
            Ok(hits) => {
                self.hits = hits;
                self.error = None;
            }
            Err(err) => {
                self.error = Some(err);
            }
        }
    }

    fn clear(&mut self) {
        self.query.clear();
        self.hits.clear();
        self.error = None;
        self.in_flight_request_id = None;
        self.pending_since = None;
        self.last_executed = None;
    }

    fn reset_on_disconnect(&mut self) {
        self.open = false;
        self.focus_input = false;
        self.clear();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CollapsibleSection {
    open: bool,
    search_override: Option<bool>,
}

impl CollapsibleSection {
    fn new(default_open: bool) -> Self {
        Self {
            open: default_open,
            search_override: None,
        }
    }

    fn is_expanded(&self, is_searching: bool, has_matches: bool) -> bool {
        if is_searching {
            self.search_override.unwrap_or(self.open || has_matches)
        } else {
            self.open
        }
    }

    fn toggle(&mut self, is_searching: bool, has_matches: bool) {
        if is_searching {
            let currently_open = self.is_expanded(true, has_matches);
            self.search_override = Some(!currently_open);
        } else {
            self.open = !self.open;
        }
    }

    fn clear_search_override(&mut self) {
        self.search_override = None;
    }
}

#[derive(Debug, Default)]
struct FilteredChannels<'a> {
    active: Vec<&'a Channel>,
    archived: Vec<&'a Channel>,
}

fn channel_matches_normalized_query(channel: &Channel, normalized_query: &str) -> bool {
    channel.name.to_lowercase().contains(normalized_query)
        || channel
            .description
            .to_lowercase()
            .contains(normalized_query)
}

fn filter_channels<'a>(channels: &'a [Channel], query: &str) -> FilteredChannels<'a> {
    let normalized = query.trim().to_lowercase();
    let mut filtered = FilteredChannels::default();
    for channel in channels {
        if !normalized.is_empty() && !channel_matches_normalized_query(channel, &normalized) {
            continue;
        }
        if channel.archived {
            filtered.archived.push(channel);
        } else {
            filtered.active.push(channel);
        }
    }
    let by_name = |a: &&Channel, b: &&Channel| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.name.cmp(&b.name))
    };
    filtered.active.sort_by(by_name);
    filtered.archived.sort_by(by_name);
    filtered
}

fn render_channel_search_box(ui: &mut egui::Ui, query: &mut String) -> egui::Response {
    let row_size = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(
        row_size,
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            let has_query = !query.is_empty();
            if has_query
                && ui
                    .add(
                        ShadcnButton::new("Clear")
                            .variant(ButtonVariant::Ghost)
                            .size(ButtonSize::IconXs)
                            .icon(lucide::X),
                    )
                    .on_hover_text("Clear channel search")
                    .clicked()
            {
                query.clear();
            }
            let edit_width = ui.available_width().max(1.0);
            let search_resp = ui.add(
                Input::new(query)
                    .id_salt("sidebar_channel_search")
                    .hint("Search channels...")
                    .max_width(edit_width),
            );
            if (search_resp.has_focus() || search_resp.lost_focus())
                && ui.input(|i| i.key_pressed(egui::Key::Escape))
            {
                query.clear();
            }
            search_resp
        },
    )
    .inner
}

fn render_collapsible_section_header(
    ui: &mut egui::Ui,
    title: &str,
    open: bool,
    count: Option<usize>,
) -> bool {
    let resp = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let (rect, icon_resp) =
                ui.allocate_exact_size(egui::vec2(10.0, 12.0), egui::Sense::click());
            let c = rect.center();
            let color = ui.visuals().weak_text_color();
            let pts = if open {
                vec![
                    egui::pos2(c.x - 3.5, c.y - 2.0),
                    egui::pos2(c.x + 3.5, c.y - 2.0),
                    egui::pos2(c.x, c.y + 3.0),
                ]
            } else {
                vec![
                    egui::pos2(c.x - 2.0, c.y - 3.5),
                    egui::pos2(c.x + 3.0, c.y),
                    egui::pos2(c.x - 2.0, c.y + 3.5),
                ]
            };
            ui.painter()
                .add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));

            let label = match count {
                Some(n) => format!("{title} ({n})"),
                None => title.to_string(),
            };
            let btn_resp =
                ui.add(egui::Button::new(egui::RichText::new(label).strong()).frame(false));
            icon_resp.union(btn_resp)
        })
        .inner;

    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn apply_mention_completion(
    ctx: &egui::Context,
    input_id: egui::Id,
    text: &mut String,
    mention: &ActiveMention,
    handle: &str,
) {
    let chars: Vec<char> = text.chars().collect();
    let start = mention.start_char.min(chars.len());
    let end = mention.end_char.min(chars.len());

    let before: String = chars[..start].iter().collect();
    let after: String = chars[end..].iter().collect();
    let needs_space = !after.starts_with(' ');
    let inserted = if needs_space {
        format!("@{handle} ")
    } else {
        format!("@{handle}")
    };
    let new_cursor_char = start + inserted.chars().count() + usize::from(!needs_space);

    *text = format!("{before}{inserted}{after}");

    if let Some(mut state) = egui::text_edit::TextEditState::load(ctx, input_id) {
        state
            .cursor
            .set_char_range(Some(CCursorRange::one(CCursor::new(new_cursor_char))));
        state.store(ctx, input_id);
    }
    ctx.memory_mut(|m| m.request_focus(input_id));
}

fn format_inline_channel_description(description: &str) -> String {
    description
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Renders a multiline channel description editor with a live character counter.
/// Returns `true` when the description length is within `MAX_CHANNEL_DESCRIPTION_LEN`.
fn render_channel_description_input(
    ui: &mut egui::Ui,
    id_salt: &str,
    description: &mut String,
) -> bool {
    let max_len = relaypod_core::store::MAX_CHANNEL_DESCRIPTION_LEN;
    let char_count = description.chars().count();
    let over_limit = char_count > max_len;
    let palette = *ShadcnTheme::current(ui.ctx()).palette();

    ui.horizontal(|ui| {
        ui.add(ShadcnLabel::new("Description"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let color = if over_limit {
                palette.destructive
            } else {
                palette.muted_foreground
            };
            ui.label(
                egui::RichText::new(format!("{char_count}/{max_len}"))
                    .size(11.0)
                    .color(color),
            );
        });
    });
    ui.add_space(6.0);

    egui::ScrollArea::vertical()
        .id_salt((id_salt, "channel_desc_scroll"))
        .max_height(200.0)
        .show(ui, |ui| {
            ui.add(
                Textarea::new(description)
                    .desired_width(f32::INFINITY)
                    .invalid(over_limit)
                    .hint_text("Optional channel purpose or context for humans and agents"),
            );
        });

    if over_limit {
        ui.colored_label(
            palette.destructive,
            format!("Description must be at most {max_len} characters."),
        );
    }

    !over_limit
}

fn render_draft_composer(
    ui: &mut egui::Ui,
    id_salt: &str,
    draft: &mut Draft,
    mention_state: &mut MentionState,
    hint_text: &str,
    identities: &[Identity],
) -> bool {
    let pending = draft.is_pending();
    if pending {
        ui.label("Sending…");
    }
    ui.add_enabled_ui(!pending, |ui| {
        render_composer(
            ui,
            id_salt,
            &mut draft.text,
            mention_state,
            hint_text,
            identities,
        )
    })
    .inner
        && !pending
}

/// Renders a taller, rounded multiline composer with `@mention` autocomplete.
/// Returns `true` when the user submits a non-empty message.
fn render_composer(
    ui: &mut egui::Ui,
    id_salt: &str,
    text: &mut String,
    mention_state: &mut MentionState,
    hint_text: &str,
    identities: &[Identity],
) -> bool {
    let input_id = ui.make_persistent_id(id_salt);
    let has_focus = ui.is_enabled() && ui.ctx().memory(|m| m.has_focus(input_id));
    let enter_pressed = has_focus
        && ui.input_mut(|input| {
            let mut enter_pressed = false;
            input.events.retain_mut(|event| {
                if let egui::Event::Key {
                    key: egui::Key::Enter,
                    pressed: true,
                    modifiers,
                    ..
                } = event
                {
                    if modifiers.matches_exact(egui::Modifiers::NONE) {
                        enter_pressed = true;
                        return false;
                    }
                    if modifiers.matches_exact(egui::Modifiers::CTRL) && !modifiers.mac_cmd {
                        // Let the text editor handle cursor placement and undo as for Shift+Enter.
                        *modifiers = egui::Modifiers::SHIFT;
                    }
                }
                true
            });
            enter_pressed
        });
    let pointer_in_popup = mention_state
        .last_popup_rect
        .zip(ui.ctx().input(|i| i.pointer.latest_pos()))
        .is_some_and(|(rect, pos)| rect.contains(pos));

    let cursor_char = egui::text_edit::TextEditState::load(ui.ctx(), input_id)
        .and_then(|s| s.cursor.char_range())
        .map(|r| r.primary.index.0)
        .unwrap_or_else(|| text.chars().count());

    let active = find_active_mention(text, cursor_char);
    if active.is_none() {
        mention_state.dismissed_span = None;
    } else if let Some(ref act) = active {
        if let Some((d_start, ref d_query)) = mention_state.dismissed_span {
            if d_start != act.start_char || !act.query.starts_with(d_query) {
                mention_state.dismissed_span = None;
            }
        }
    }

    let matches: Vec<&Identity> = active
        .as_ref()
        .map(|act| filter_identities(identities, &act.query))
        .unwrap_or_default();

    let mut popup_active = ui.is_enabled()
        && (has_focus || pointer_in_popup)
        && active.is_some()
        && !matches.is_empty()
        && mention_state.dismissed_span.is_none();

    let mut send_triggered = false;

    if popup_active {
        if mention_state.selected_idx >= matches.len() {
            mention_state.selected_idx = 0;
        }
        if has_focus {
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)) {
                mention_state.selected_idx = (mention_state.selected_idx + 1) % matches.len();
            }
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)) {
                mention_state.selected_idx = if mention_state.selected_idx == 0 {
                    matches.len() - 1
                } else {
                    mention_state.selected_idx - 1
                };
            }
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                if let Some(ref act) = active {
                    mention_state.dismissed_span = Some((act.start_char, act.query.clone()));
                }
                popup_active = false;
            }
            let accept = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab))
                || enter_pressed;
            if accept {
                if let Some(ref act) = active {
                    let chosen = matches[mention_state.selected_idx].handle.clone();
                    apply_mention_completion(ui.ctx(), input_id, text, act, &chosen);
                    mention_state.selected_idx = 0;
                    popup_active = false;
                }
            }
        }
    } else if enter_pressed {
        send_triggered = true;
    }

    let theme = ShadcnTheme::current(ui.ctx());
    let palette = *theme.palette();
    let composer_radius = theme.radius_lg().round().clamp(0.0, u8::MAX as f32) as u8;
    let popup_radius = theme.radius_md().round().clamp(0.0, u8::MAX as f32) as u8;
    let border_color = if has_focus {
        palette.ring
    } else {
        palette.border
    };

    let frame_resp = egui::Frame::new()
        .fill(palette.card)
        .stroke(Stroke::new(
            if has_focus { 1.5_f32 } else { 1.0_f32 },
            border_color,
        ))
        .corner_radius(CornerRadius::same(composer_radius))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                let can_send = !text.trim().is_empty();
                let btn = ShadcnButton::new("Send")
                    .size(ButtonSize::Sm)
                    .icon(lucide::SEND);

                if ui.add_enabled(can_send, btn).clicked() {
                    send_triggered = true;
                }

                ui.add_space(4.0);
                let edit_width = ui.available_width().max(40.0);
                ui.vertical(|ui| {
                    ui.set_width(edit_width);
                    ui.set_max_width(edit_width);
                    egui::ScrollArea::vertical()
                        .id_salt((id_salt, "composer_scroll"))
                        .max_height(140.0)
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(text)
                                    .id(input_id)
                                    .frame(egui::Frame::NONE)
                                    .hint_text(hint_text)
                                    .desired_rows(2)
                                    .desired_width(edit_width)
                                    .min_size(egui::vec2(edit_width, 44.0)),
                            );
                        });
                });
            });
        });

    if popup_active {
        if let Some(ref act) = active {
            let anchor = frame_resp.response.rect.left_top() - egui::vec2(0.0, 6.0);
            let popup_id = ui.make_persistent_id(format!("{id_salt}_mention_popup"));
            let popup_width = frame_resp.response.rect.width().clamp(200.0, 320.0);

            let area_resp = egui::Area::new(popup_id)
                .order(egui::Order::Foreground)
                .fixed_pos(anchor)
                .pivot(egui::Align2::LEFT_BOTTOM)
                .show(ui.ctx(), |ui| {
                    egui::Frame::new()
                        .fill(palette.popover)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .corner_radius(CornerRadius::same(popup_radius))
                        .inner_margin(Margin::same(6))
                        .shadow(egui::Shadow {
                            offset: [0, 4],
                            blur: 12,
                            spread: 0,
                            color: Color32::from_black_alpha(90),
                        })
                        .show(ui, |ui| {
                            ui.set_width(popup_width);
                            egui::ScrollArea::vertical()
                                .max_height(200.0)
                                .show(ui, |ui| {
                                    for (idx, id) in matches.iter().enumerate() {
                                        let is_selected = idx == mention_state.selected_idx;
                                        let row_bg = if is_selected {
                                            palette.accent
                                        } else {
                                            Color32::TRANSPARENT
                                        };

                                        let row_resp = egui::Frame::new()
                                            .fill(row_bg)
                                            .corner_radius(CornerRadius::same(6))
                                            .inner_margin(Margin::symmetric(8, 6))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.horizontal(|ui| {
                                                    draw_kind_badge(ui, id.kind);
                                                    ui.strong(format!("@{}", id.handle));
                                                });
                                            })
                                            .response
                                            .interact(egui::Sense::click());

                                        if row_resp.hovered() {
                                            mention_state.selected_idx = idx;
                                        }
                                        if row_resp.clicked() {
                                            apply_mention_completion(
                                                ui.ctx(),
                                                input_id,
                                                text,
                                                act,
                                                &id.handle,
                                            );
                                            mention_state.selected_idx = 0;
                                            mention_state.last_popup_rect = None;
                                        }
                                    }
                                });
                        });
                });
            mention_state.last_popup_rect = Some(area_resp.response.rect);
        }
    } else {
        mention_state.last_popup_rect = None;
    }

    send_triggered && !text.trim().is_empty()
}

fn draw_status_dot(ui: &mut egui::Ui, color: Color32, filled: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
    let center = rect.center();
    if filled {
        ui.painter().circle_filled(center, 4.0, color);
    } else {
        ui.painter()
            .circle_stroke(center, 3.5, Stroke::new(1.5_f32, color));
    }
}

fn draw_presence_dot(ui: &mut egui::Ui, online: bool) {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
    let center = rect.center();
    if online {
        ui.painter()
            .circle_filled(center, 3.6, Color32::from_rgb(74, 222, 128));
        resp.on_hover_text("Live");
    } else {
        let dim = if ui.visuals().dark_mode {
            Color32::from_rgb(75, 82, 96)
        } else {
            Color32::from_rgb(185, 192, 204)
        };
        ui.painter()
            .circle_stroke(center, 3.0, Stroke::new(1.2_f32, dim));
        resp.on_hover_text("Offline");
    }
}

fn draw_kind_badge(ui: &mut egui::Ui, kind: IdentityKind) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
    let c = rect.center();
    match kind {
        IdentityKind::Human => {
            ui.painter()
                .circle_filled(c, 3.8, Color32::from_rgb(96, 165, 250));
        }
        IdentityKind::Agent => {
            let r = 4.2;
            let pts = vec![
                egui::pos2(c.x, c.y - r),
                egui::pos2(c.x + r, c.y),
                egui::pos2(c.x, c.y + r),
                egui::pos2(c.x - r, c.y),
            ];
            ui.painter().add(egui::Shape::convex_polygon(
                pts,
                Color32::from_rgb(167, 139, 250),
                Stroke::NONE,
            ));
        }
    }
}

fn draw_activity_dots(ui: &mut egui::Ui, state: ActivityState) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(26.0, 14.0), egui::Sense::hover());
    let base_y = rect.center().y + 1.0;

    match state {
        ActivityState::Working => {
            let time = ui.ctx().input(|i| i.time) as f32;
            let accent = Color32::from_rgb(167, 139, 250);
            for idx in 0..3 {
                let phase = time * 5.0_f32 - (idx as f32) * 0.75_f32;
                let bounce = phase.sin().max(0.0);
                let x = rect.left() + 4.0 + (idx as f32) * 9.0;
                let y = base_y - bounce * 4.0;
                let alpha = (130.0 + bounce * 125.0) as u8;
                let color =
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), alpha);
                ui.painter().circle_filled(egui::pos2(x, y), 2.5, color);
            }
            ui.ctx().request_repaint();
        }
        ActivityState::Blocked => {
            let color = if ui.visuals().dark_mode {
                Color32::from_rgb(248, 113, 113)
            } else {
                Color32::from_rgb(220, 38, 38)
            };
            for idx in 0..3 {
                let x = rect.left() + 4.0 + (idx as f32) * 9.0;
                ui.painter()
                    .circle_filled(egui::pos2(x, base_y), 2.5, color);
            }
        }
    }
}

fn format_workers_label(handles: &[String], state: ActivityState) -> String {
    match state {
        ActivityState::Working => match handles {
            [] => String::new(),
            [one] => format!("@{one} is working..."),
            [a, b] => format!("@{a} and @{b} are working..."),
            many => format!("@{} and {} others are working...", many[0], many.len() - 1),
        },
        ActivityState::Blocked => match handles {
            [] => String::new(),
            [one] => format!("@{one} is blocked — waiting for input"),
            [a, b] => format!("@{a} and @{b} are blocked — waiting for input"),
            many => format!(
                "@{} and {} others are blocked — waiting for input",
                many[0],
                many.len() - 1
            ),
        },
    }
}

fn render_activity_banner(ui: &mut egui::Ui, handles: &[String], state: ActivityState) {
    let dark = ui.visuals().dark_mode;
    let (fill, border, text_color) = match state {
        ActivityState::Working => {
            if dark {
                (
                    Color32::from_rgb(42, 38, 56),
                    Color32::from_rgb(92, 74, 140),
                    Color32::from_rgb(216, 204, 255),
                )
            } else {
                (
                    Color32::from_rgb(243, 238, 255),
                    Color32::from_rgb(196, 181, 253),
                    Color32::from_rgb(91, 33, 182),
                )
            }
        }
        ActivityState::Blocked => {
            if dark {
                (
                    Color32::from_rgb(56, 30, 34),
                    Color32::from_rgb(165, 56, 66),
                    Color32::from_rgb(254, 202, 202),
                )
            } else {
                (
                    Color32::from_rgb(254, 242, 242),
                    Color32::from_rgb(252, 165, 165),
                    Color32::from_rgb(153, 27, 27),
                )
            }
        }
    };

    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            let max_w = ui.available_width();
            ui.set_width(max_w);
            ui.set_max_width(max_w);
            ui.horizontal_top(|ui| {
                draw_activity_dots(ui, state);
                ui.vertical(|ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(format_workers_label(handles, state))
                                .size(12.0)
                                .color(text_color),
                        )
                        .wrap(),
                    );
                });
            });
        });
}

fn can_focus_worker_in_herdr(watcher: &watch::WatcherSnapshot, worker: &ActiveWorker) -> bool {
    worker.pane_id.is_some()
        && watcher.running
        && watcher
            .token_name_for_identity(&worker.identity_id)
            .is_some()
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ActivityBannerAction {
    FocusHerdrPane(String),
    ResolveApproval {
        request_id: String,
        decision: ApprovalDecision,
    },
}

fn render_blocked_banner(
    ui: &mut egui::Ui,
    worker: &ActiveWorker,
    approval: Option<&ApprovalRequest>,
    default_peek_open: bool,
    can_focus_locally: bool,
) -> Option<ActivityBannerAction> {
    let dark = ui.visuals().dark_mode;
    let (fill, border, text_color, peek_bg, peek_border, peek_text) = if dark {
        (
            Color32::from_rgb(56, 30, 34),
            Color32::from_rgb(165, 56, 66),
            Color32::from_rgb(254, 202, 202),
            Color32::from_rgb(34, 20, 24),
            Color32::from_rgb(110, 42, 50),
            Color32::from_rgb(245, 224, 224),
        )
    } else {
        (
            Color32::from_rgb(254, 242, 242),
            Color32::from_rgb(252, 165, 165),
            Color32::from_rgb(153, 27, 27),
            Color32::from_rgb(255, 250, 250),
            Color32::from_rgb(254, 202, 202),
            Color32::from_rgb(80, 20, 20),
        )
    };

    let peek_id = ui.make_persistent_id((
        "blocked_peek_open",
        &worker.identity_id,
        &worker.channel_id,
        &worker.thread_id,
        default_peek_open,
    ));
    let mut peek_open = ui
        .data_mut(|d| d.get_temp::<bool>(peek_id))
        .unwrap_or(default_peek_open);
    let mut action: Option<ActivityBannerAction> = None;
    let detail_text = approval
        .and_then(|a| a.detail.as_deref())
        .or(worker.detail.as_deref());

    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            let max_w = ui.available_width();
            ui.set_width(max_w);
            ui.set_max_width(max_w);
            let header_label = match approval {
                Some(req) => format!("@{} needs approval: {}", worker.handle, req.summary),
                None => format_workers_label(
                    std::slice::from_ref(&worker.handle),
                    ActivityState::Blocked,
                ),
            };
            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                if can_focus_locally {
                    if let Some(ref pane_id) = worker.pane_id {
                        if ui
                            .add(
                                ShadcnButton::new("Focus in Herdr")
                                    .variant(ButtonVariant::Outline)
                                    .size(ButtonSize::Xs),
                            )
                            .on_hover_text(format!("Focus pane {pane_id} in Herdr"))
                            .clicked()
                        {
                            action = Some(ActivityBannerAction::FocusHerdrPane(pane_id.clone()));
                        }
                    }
                }
                if detail_text.is_some() {
                    let toggle_label = if peek_open { "Hide peek" } else { "Peek" };
                    if ui
                        .add(
                            ShadcnButton::new(toggle_label)
                                .variant(ButtonVariant::Ghost)
                                .size(ButtonSize::Xs),
                        )
                        .on_hover_text("Toggle read-only preview of the blocking prompt")
                        .clicked()
                    {
                        peek_open = !peek_open;
                        ui.data_mut(|d| d.insert_temp(peek_id, peek_open));
                    }
                }
                let text_w = ui.available_width().max(1.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(text_w, 0.0),
                    egui::Layout::left_to_right(egui::Align::TOP),
                    |ui| {
                        draw_activity_dots(ui, ActivityState::Blocked);
                        ui.vertical(|ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(header_label)
                                        .size(12.0)
                                        .color(text_color),
                                )
                                .wrap(),
                            );
                        });
                    },
                );
            });

            if let Some(req) = approval {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            ShadcnButton::new("Approve")
                                .size(ButtonSize::Xs)
                                .icon(lucide::CHECK),
                        )
                        .on_hover_text("Approve this permission request once")
                        .clicked()
                    {
                        action = Some(ActivityBannerAction::ResolveApproval {
                            request_id: req.request_id.clone(),
                            decision: ApprovalDecision::Approve,
                        });
                    }
                    if ui
                        .add(
                            ShadcnButton::new("Always allow")
                                .variant(ButtonVariant::Secondary)
                                .size(ButtonSize::Xs),
                        )
                        .on_hover_text("Approve and don't ask again for this permission in the current session")
                        .clicked()
                    {
                        action = Some(ActivityBannerAction::ResolveApproval {
                            request_id: req.request_id.clone(),
                            decision: ApprovalDecision::ApproveForSession,
                        });
                    }
                    if ui
                        .add(
                            ShadcnButton::new("Deny")
                                .variant(ButtonVariant::Destructive)
                                .size(ButtonSize::Xs)
                                .icon(lucide::X),
                        )
                        .on_hover_text("Deny this agent permission request")
                        .clicked()
                    {
                        action = Some(ActivityBannerAction::ResolveApproval {
                            request_id: req.request_id.clone(),
                            decision: ApprovalDecision::Deny,
                        });
                    }
                });
            }

            if peek_open {
                if let Some(detail) = detail_text {
                    ui.add_space(6.0);
                    egui::Frame::new()
                        .fill(peek_bg)
                        .stroke(Stroke::new(1.0_f32, peek_border))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(8, 6))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            egui::ScrollArea::both()
                                .id_salt(peek_id.with("scroll"))
                                .max_height(180.0)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(detail)
                                                .monospace()
                                                .size(11.5)
                                                .color(peek_text),
                                        )
                                        .selectable(true),
                                    );
                                });
                        });
                }
            }
        });

    action
}

fn render_working_progress_banner(
    ui: &mut egui::Ui,
    worker: &ActiveWorker,
    detail: &str,
    default_live_open: bool,
) {
    let dark = ui.visuals().dark_mode;
    let (fill, border, text_color, live_bg, live_border, live_text) = if dark {
        (
            Color32::from_rgb(42, 38, 56),
            Color32::from_rgb(92, 74, 140),
            Color32::from_rgb(216, 204, 255),
            Color32::from_rgb(26, 23, 38),
            Color32::from_rgb(72, 58, 112),
            Color32::from_rgb(228, 222, 248),
        )
    } else {
        (
            Color32::from_rgb(243, 238, 255),
            Color32::from_rgb(196, 181, 253),
            Color32::from_rgb(91, 33, 182),
            Color32::from_rgb(250, 248, 255),
            Color32::from_rgb(216, 204, 255),
            Color32::from_rgb(59, 25, 118),
        )
    };

    let live_id = ui.make_persistent_id((
        "working_live_open",
        &worker.identity_id,
        &worker.channel_id,
        &worker.thread_id,
        default_live_open,
    ));
    let mut live_open = ui
        .data_mut(|d| d.get_temp::<bool>(live_id))
        .unwrap_or(default_live_open);

    let first_line = detail.lines().next().unwrap_or("").trim();
    let step_label = first_line
        .strip_prefix("Step: ")
        .filter(|s| !s.is_empty())
        .map(|s| format!("@{} is working — {s}", worker.handle))
        .unwrap_or_else(|| format!("@{} is working...", worker.handle));
    let body_text = detail
        .strip_prefix(first_line)
        .map(str::trim)
        .filter(|s| !s.is_empty() && first_line.starts_with("Step: "))
        .unwrap_or(detail);

    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            let max_w = ui.available_width();
            ui.set_width(max_w);
            ui.set_max_width(max_w);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                let toggle_label = if live_open { "Hide live" } else { "Live" };
                if ui
                    .add(
                        ShadcnButton::new(toggle_label)
                            .variant(ButtonVariant::Ghost)
                            .size(ButtonSize::Xs),
                    )
                    .on_hover_text("Toggle live streaming progress from this agent")
                    .clicked()
                {
                    live_open = !live_open;
                    ui.data_mut(|d| d.insert_temp(live_id, live_open));
                }
                let text_w = ui.available_width().max(1.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(text_w, 0.0),
                    egui::Layout::left_to_right(egui::Align::TOP),
                    |ui| {
                        draw_activity_dots(ui, ActivityState::Working);
                        ui.vertical(|ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&step_label)
                                        .size(12.0)
                                        .color(text_color),
                                )
                                .wrap(),
                            );
                        });
                    },
                );
            });

            if live_open && !body_text.is_empty() {
                ui.add_space(6.0);
                egui::Frame::new()
                    .fill(live_bg)
                    .stroke(Stroke::new(1.0_f32, live_border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::both()
                            .id_salt(live_id.with("scroll"))
                            .max_height(160.0)
                            .stick_to_bottom(true)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(body_text)
                                            .monospace()
                                            .size(11.5)
                                            .color(live_text),
                                    )
                                    .selectable(true),
                                );
                            });
                    });
            }
        });
}

fn render_activity_banners(
    ui: &mut egui::Ui,
    workers: &[ActiveWorker],
    pending_approvals: &[ApprovalRequest],
    default_peek_open: bool,
    watcher: &watch::WatcherSnapshot,
) -> Option<ActivityBannerAction> {
    let blocked: Vec<&ActiveWorker> = workers
        .iter()
        .filter(|w| w.state == ActivityState::Blocked)
        .collect();
    let working_with_progress: Vec<(&ActiveWorker, &str)> = workers
        .iter()
        .filter(|w| w.state == ActivityState::Working)
        .filter_map(|w| w.detail.as_deref().map(|d| (w, d)))
        .collect();
    let working_plain: Vec<String> = workers
        .iter()
        .filter(|w| w.state == ActivityState::Working && w.detail.is_none())
        .map(|w| w.handle.clone())
        .collect();

    let mut action: Option<ActivityBannerAction> = None;
    let mut rendered_any = false;
    for worker in &blocked {
        if rendered_any {
            ui.add_space(4.0);
        }
        let can_focus = can_focus_worker_in_herdr(watcher, worker);
        let approval = pending_approvals.iter().find(|a| {
            a.identity_id == worker.identity_id
                && a.channel_id == worker.channel_id
                && a.thread_id == worker.thread_id
        });
        if let Some(act) = render_blocked_banner(ui, worker, approval, default_peek_open, can_focus)
        {
            action = Some(act);
        }
        rendered_any = true;
    }
    for (worker, detail) in &working_with_progress {
        if rendered_any {
            ui.add_space(4.0);
        }
        render_working_progress_banner(ui, worker, detail, default_peek_open);
        rendered_any = true;
    }
    if !working_plain.is_empty() {
        if rendered_any {
            ui.add_space(4.0);
        }
        render_activity_banner(ui, &working_plain, ActivityState::Working);
    }
    action
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CardUnreadState {
    self_unacked: bool,
    thread_unread_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum MessageCardAction {
    None,
    OpenThread,
    AckThread,
    UnackMessage,
    Delete,
    FocusHerdrPane(String),
    ResolveApproval {
        request_id: String,
        decision: ApprovalDecision,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ThreadBubbleAction {
    None,
    Ack,
    Unack,
}

fn message_scroll_content_margin(ui: &egui::Ui) -> Margin {
    let scroll = &ui.spacing().scroll;
    let right = (scroll.bar_width + scroll.bar_outer_margin + scroll.bar_inner_margin)
        .ceil()
        .clamp(12.0, 24.0) as i8;
    Margin {
        left: 2,
        right,
        top: 2,
        bottom: 2,
    }
}

fn unacked_border_stroke(dark_mode: bool, normal_width: f32) -> Stroke {
    let color = if dark_mode {
        Color32::from_rgb(249, 115, 22)
    } else {
        Color32::from_rgb(234, 88, 12)
    };
    Stroke::new((normal_width * 2.0).max(2.0), color)
}

fn render_message_card(
    ui: &mut egui::Ui,
    msg: &Message,
    can_delete: bool,
    workers: &[ActiveWorker],
    pending_approvals: &[ApprovalRequest],
    unread: CardUnreadState,
    watcher: &watch::WatcherSnapshot,
) -> MessageCardAction {
    let mut action = MessageCardAction::None;
    let theme = ShadcnTheme::current(ui.ctx());
    let palette = *theme.palette();
    let card_radius = theme.radius_lg().round().clamp(0.0, u8::MAX as f32) as u8;
    let mut frame = egui::Frame::new()
        .fill(palette.card)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(card_radius))
        .inner_margin(Margin::symmetric(12, 10));
    if unread.thread_unread_count > 0 {
        frame = frame.stroke(unacked_border_stroke(
            ui.visuals().dark_mode,
            frame.stroke.width,
        ));
    }
    let frame_resp = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            draw_kind_badge(ui, msg.author_kind);
            ui.strong(format!("@{}", msg.author_handle));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = if msg.reply_count > 0 {
                    format!("{} replies", msg.reply_count)
                } else {
                    "Thread".to_string()
                };
                if ui
                    .add(
                        ShadcnButton::new(label)
                            .variant(ButtonVariant::Ghost)
                            .size(ButtonSize::Xs)
                            .icon(lucide::MESSAGE_CIRCLE),
                    )
                    .clicked()
                {
                    action = MessageCardAction::OpenThread;
                }
            });
        });
        ui.add_space(4.0);
        if unread.thread_unread_count > 0 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                let ack_label = if unread.thread_unread_count > 1 {
                    format!("Ack ({})", unread.thread_unread_count)
                } else {
                    "Ack".to_string()
                };
                if ui
                    .add(
                        ShadcnButton::new(ack_label)
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Xs)
                            .icon(lucide::CHECK),
                    )
                    .on_hover_text("Acknowledge all unread items in this thread")
                    .clicked()
                {
                    action = MessageCardAction::AckThread;
                }
                ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    ui.set_width(ui.available_width());
                    markdown::render_markdown(ui, &msg.body);
                });
            });
        } else {
            markdown::render_markdown(ui, &msg.body);
        }
        if !workers.is_empty() {
            ui.add_space(6.0);
            if let Some(banner_action) =
                render_activity_banners(ui, workers, pending_approvals, false, watcher)
            {
                action = match banner_action {
                    ActivityBannerAction::FocusHerdrPane(pane_id) => {
                        MessageCardAction::FocusHerdrPane(pane_id)
                    }
                    ActivityBannerAction::ResolveApproval {
                        request_id,
                        decision,
                    } => MessageCardAction::ResolveApproval {
                        request_id,
                        decision,
                    },
                };
            }
        }
    });

    let popup_id = ui.make_persistent_id(("msg_card_ctx", &msg.id));
    let opened = ui.rect_contains_pointer(frame_resp.response.rect)
        && ui.input(|i| i.pointer.secondary_clicked());
    egui::Popup::new(
        popup_id,
        ui.ctx().clone(),
        egui::PopupAnchor::PointerFixed,
        ui.layer_id(),
    )
    .kind(egui::PopupKind::Menu)
    .width(150.0)
    .open_memory(opened.then_some(egui::SetOpenCommand::Bool(true)))
    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
    .show(|ui| {
        let ack_label = if unread.thread_unread_count > 1 {
            format!("Ack ({})", unread.thread_unread_count)
        } else {
            "Ack".to_string()
        };
        if ui
            .add_enabled(
                unread.thread_unread_count > 0,
                ShadcnButton::new(ack_label)
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Sm),
            )
            .clicked()
        {
            action = MessageCardAction::AckThread;
            ui.close();
        }
        if ui
            .add_enabled(
                !unread.self_unacked,
                ShadcnButton::new("UnAck")
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Sm),
            )
            .clicked()
        {
            action = MessageCardAction::UnackMessage;
            ui.close();
        }
        ui.add(Separator::new());
        if ui
            .add(
                ShadcnButton::new("Open thread")
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Sm),
            )
            .clicked()
        {
            action = MessageCardAction::OpenThread;
            ui.close();
        }
        if can_delete
            && ui
                .add(
                    ShadcnButton::new("Delete")
                        .variant(ButtonVariant::Destructive)
                        .size(ButtonSize::Sm),
                )
                .clicked()
        {
            action = MessageCardAction::Delete;
            ui.close();
        }
    });

    action
}

/// Renders a thread message as a chat bubble:
/// - Own messages (`is_me == true`): left-aligned with space on the right.
/// - Other party's messages (`is_me == false`): right-aligned with space on the left.
fn render_thread_bubble(
    ui: &mut egui::Ui,
    msg: &Message,
    is_me: bool,
    is_unacked: bool,
) -> ThreadBubbleAction {
    let dark = ui.visuals().dark_mode;
    let total_width = ui.available_width();
    let side_gap = (total_width * 0.16).clamp(32.0, 72.0).round() as i8;

    let (fill, border) = if is_me {
        if dark {
            (
                Color32::from_rgb(32, 50, 74),
                Color32::from_rgb(56, 86, 128),
            )
        } else {
            (
                Color32::from_rgb(219, 234, 254),
                Color32::from_rgb(147, 197, 253),
            )
        }
    } else if dark {
        (Color32::from_rgb(38, 41, 49), Color32::from_rgb(60, 65, 78))
    } else {
        (
            Color32::from_rgb(241, 243, 247),
            Color32::from_rgb(212, 217, 226),
        )
    };

    let outer = if is_me {
        Margin {
            left: 0,
            right: side_gap,
            top: 0,
            bottom: 0,
        }
    } else {
        Margin {
            left: side_gap,
            right: 0,
            top: 0,
            bottom: 0,
        }
    };

    let stroke = if is_unacked {
        unacked_border_stroke(dark, 1.0)
    } else {
        Stroke::new(1.0_f32, border)
    };

    let frame_resp = egui::Frame::new()
        .outer_margin(outer)
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                draw_kind_badge(ui, msg.author_kind);
                ui.strong(format!("@{}", msg.author_handle));
            });
            ui.add_space(3.0);
            markdown::render_markdown(ui, &msg.body);
        });

    let mut bubble_rect = frame_resp.response.rect;
    bubble_rect.min.x += f32::from(outer.left);
    bubble_rect.max.x -= f32::from(outer.right);

    let mut action = ThreadBubbleAction::None;
    let popup_id = ui.make_persistent_id(("thread_bubble_ctx", &msg.id));
    let opened =
        ui.rect_contains_pointer(bubble_rect) && ui.input(|i| i.pointer.secondary_clicked());
    egui::Popup::new(
        popup_id,
        ui.ctx().clone(),
        egui::PopupAnchor::PointerFixed,
        ui.layer_id(),
    )
    .kind(egui::PopupKind::Menu)
    .width(120.0)
    .open_memory(opened.then_some(egui::SetOpenCommand::Bool(true)))
    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
    .show(|ui| {
        if ui
            .add_enabled(
                is_unacked,
                ShadcnButton::new("Ack")
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Sm),
            )
            .clicked()
        {
            action = ThreadBubbleAction::Ack;
            ui.close();
        }
        if ui
            .add_enabled(
                !is_unacked,
                ShadcnButton::new("UnAck")
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Sm),
            )
            .clicked()
        {
            action = ThreadBubbleAction::Unack;
            ui.close();
        }
    });

    action
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_test_ui(
        ctx: &egui::Context,
        input: egui::RawInput,
        f: impl FnMut(&mut egui::Ui),
    ) -> egui::FullOutput {
        let mut out = ctx.run_ui(input, f);
        out.textures_delta.clear();
        out
    }

    #[test]
    fn pending_composer_ignores_enter_and_keeps_visible_text() {
        let ctx = egui::Context::default();
        let target = ComposerTarget {
            channel_id: "general".into(),
            parent_id: None,
        };
        let mut composers = Composers::default();
        composers.draft(&target).text = "Keep this while sending".into();
        let mut mention = MentionState::default();
        let _ = run_test_ui(&ctx, egui::RawInput::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.memory_mut(|memory| {
                    memory.request_focus(ui.make_persistent_id("pending_input"))
                });
                render_draft_composer(
                    ui,
                    "pending_input",
                    composers.draft(&target),
                    &mut mention,
                    "Message",
                    &[],
                );
            });
        });
        composers.submit(&target, String::new()).unwrap();
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        let mut submitted = false;
        let _ = run_test_ui(&ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                submitted = render_draft_composer(
                    ui,
                    "pending_input",
                    composers.draft(&target),
                    &mut mention,
                    "Message",
                    &[],
                );
            });
        });
        assert!(!submitted);
        assert_eq!(composers.draft(&target).text, "Keep this while sending");
        assert!(composers.draft(&target).is_pending());
    }

    #[test]
    fn detects_active_mention_tokens() {
        assert_eq!(
            find_active_mention("@", 1),
            Some(ActiveMention {
                start_char: 0,
                end_char: 1,
                query: "".into()
            })
        );
        assert_eq!(
            find_active_mention("hello @cl", 9),
            Some(ActiveMention {
                start_char: 6,
                end_char: 9,
                query: "cl".into()
            })
        );
        assert_eq!(find_active_mention("email@example.com", 10), None);
        assert_eq!(find_active_mention("hello @claude ", 14), None);
    }

    #[test]
    fn finds_last_mentioned_handle_excluding_self() {
        let mk = |handle: &str, kind: IdentityKind| Identity {
            id: handle.into(),
            handle: handle.into(),
            kind,
            owner_id: None,
            unread_count: 0,
            online: false,
            busy: false,
            is_admin: false,
            created_at: 0,
            agent_config: None,
        };
        let ids = vec![
            mk("alice", IdentityKind::Human),
            mk("codex-local", IdentityKind::Agent),
            mk("claude", IdentityKind::Agent),
        ];

        assert_eq!(
            last_mentioned_handle_in_text(
                "Hey @codex-local and @claude, check with @alice",
                &ids,
                Some("alice"),
            )
            .as_deref(),
            Some("claude")
        );
        assert_eq!(
            last_mentioned_handle_in_text("email@codex-local.com @unknown", &ids, Some("alice")),
            None
        );
    }

    #[test]
    fn filters_channels_case_insensitively_by_name_and_description() {
        let mk = |id: &str, name: &str, description: &str, archived: bool| Channel {
            id: id.into(),
            name: name.into(),
            description: description.into(),
            archived,
            archived_at: archived.then_some(1),
            created_at: 0,
            created_by: None,
        };
        let channels = vec![
            mk("c2", "relaypod", "Backend and UI work", false),
            mk("c4", "Alpha", "Top alphabetically", false),
            mk("c1", "general", "Shared workspace", false),
            mk("c5", "zeta-old", "Oldest archive", true),
            mk("c3", "legacy-ops", "Old incident triage", true),
        ];

        let all = filter_channels(&channels, "   ");
        assert_eq!(
            all.active
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>(),
            vec!["Alpha", "general", "relaypod"]
        );
        assert_eq!(
            all.archived
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>(),
            vec!["legacy-ops", "zeta-old"]
        );

        let by_name = filter_channels(&channels, "RELAY");
        assert_eq!(by_name.active.len(), 1);
        assert_eq!(by_name.active[0].id, "c2");
        assert!(by_name.archived.is_empty());

        let by_desc = filter_channels(&channels, "TRIAGE");
        assert!(by_desc.active.is_empty());
        assert_eq!(by_desc.archived.len(), 1);
        assert_eq!(by_desc.archived[0].id, "c3");

        let none = filter_channels(&channels, "nonexistent");
        assert!(none.active.is_empty());
        assert!(none.archived.is_empty());
    }

    #[test]
    fn collapsible_section_stays_foldable_during_search_and_restores_preference() {
        let mut archived = CollapsibleSection::new(false);
        assert!(!archived.is_expanded(false, true));

        // Auto-expands during search when matches exist.
        assert!(archived.is_expanded(true, true));

        // Clicking during search folds immediately without mutating saved preference.
        archived.toggle(true, true);
        assert!(!archived.is_expanded(true, true));
        assert!(!archived.open);

        // Clicking again unfolds during search.
        archived.toggle(true, true);
        assert!(archived.is_expanded(true, true));
        assert!(!archived.open);

        // Clearing search restores pre-search folded state.
        archived.clear_search_override();
        assert!(!archived.is_expanded(false, true));

        // Clicking outside search updates saved preference.
        archived.toggle(false, true);
        assert!(archived.is_expanded(false, true));
    }

    #[test]
    fn escape_clears_focused_channel_search_input() {
        let ctx = egui::Context::default();
        let mut query = "legacy".to_string();

        // First pass: render search input and focus it.
        let _ = run_test_ui(&ctx, egui::RawInput::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let resp = render_channel_search_box(ui, &mut query);
                resp.request_focus();
            });
        });
        assert_eq!(query, "legacy");

        // Second pass: press Escape while focused.
        let esc_input = egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        let _ = run_test_ui(&ctx, esc_input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                render_channel_search_box(ui, &mut query);
            });
        });
        assert!(query.is_empty(), "expected Escape to clear search query");
    }

    #[test]
    fn composer_enter_shortcuts() {
        let identities = [Identity {
            id: "alice".into(),
            handle: "alice".into(),
            kind: IdentityKind::Human,
            owner_id: None,
            unread_count: 0,
            online: false,
            busy: false,
            is_admin: false,
            created_at: 0,
            agent_config: None,
        }];
        for (modifiers, draft, cursor, expected_text, expected_send) in [
            (egui::Modifiers::CTRL, "aéb", 2, "aé\nb", false),
            (
                egui::Modifiers::CTRL | egui::Modifiers::COMMAND,
                "aéb",
                2,
                "aé\nb",
                false,
            ),
            (egui::Modifiers::SHIFT, "aéb", 2, "aé\nb", false),
            (egui::Modifiers::CTRL, "@al", 3, "@al\n", false),
            (egui::Modifiers::SHIFT, "@al", 3, "@al\n", false),
            (egui::Modifiers::NONE, "@al", 3, "@alice ", false),
            (egui::Modifiers::NONE, "hello", 5, "hello", true),
        ] {
            let ctx = egui::Context::default();
            let mut text = draft.to_owned();
            let mut mention_state = MentionState::default();
            let mut submitted = false;
            let input = egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::Enter,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                }],
                ..Default::default()
            };

            let _ = run_test_ui(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let id = ui.make_persistent_id("composer");
                    ui.memory_mut(|mem| mem.request_focus(id));
                    let mut state = egui::text_edit::TextEditState::default();
                    state
                        .cursor
                        .set_char_range(Some(CCursorRange::one(CCursor::new(cursor))));
                    state.store(ui.ctx(), id);
                    submitted = render_composer(
                        ui,
                        "composer",
                        &mut text,
                        &mut mention_state,
                        "",
                        &identities,
                    );
                });
            });

            assert_eq!(text, expected_text, "{modifiers:?} + Enter on {draft:?}");
            assert_eq!(
                submitted, expected_send,
                "{modifiers:?} + Enter on {draft:?}"
            );
        }
    }

    #[test]
    fn channel_search_box_does_not_expand_sidebar_width() {
        let ctx = egui::Context::default();
        configure_style(&ctx);

        let run_frame = |query: &mut String| -> f32 {
            let mut panel_width = 0.0;
            let _ = run_test_ui(&ctx, egui::RawInput::default(), |ui| {
                let resp = egui::Panel::left("sidebar")
                    .default_size(220.0)
                    .show(ui, |ui| {
                        render_channel_search_box(ui, query);
                    });
                panel_width = resp.response.rect.width();
            });
            panel_width
        };

        let mut query = String::new();
        let initial_width = run_frame(&mut query);
        let baseline_width = run_frame(&mut query);
        assert!(
            (baseline_width - initial_width).abs() < 0.1,
            "baseline width drifted: {initial_width} -> {baseline_width}"
        );

        query = "a".to_string();
        for frame in 0..10 {
            let width = run_frame(&mut query);
            assert!(
                (width - baseline_width).abs() < 0.1,
                "sidebar expanded on frame {frame} with query {query:?}: baseline {baseline_width}, got {width}"
            );
        }

        query = "very-long-channel-search-query-that-exceeds-sidebar-width".to_string();
        for frame in 0..5 {
            let width = run_frame(&mut query);
            assert!(
                (width - baseline_width).abs() < 0.1,
                "sidebar expanded on frame {frame} with long query: baseline {baseline_width}, got {width}"
            );
        }
    }

    #[test]
    fn composer_never_overflows_into_thread_pane_on_narrow_window() {
        let ctx = egui::Context::default();
        configure_style(&ctx);

        let mut channel_text = String::new();
        let mut channel_mention = MentionState::default();
        let mut thread_text = String::new();
        let mut thread_mention = MentionState::default();

        for screen_w in [820.0_f32, 640.0_f32] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(screen_w, 600.0),
                )),
                ..Default::default()
            };

            let mut thread_left = 0.0_f32;
            let mut composer_right = 0.0_f32;

            for _ in 0..3 {
                let _ = run_test_ui(&ctx, input.clone(), |ui| {
                    egui::Panel::left("sidebar")
                        .default_size(220.0)
                        .show(ui, |ui| {
                            ui.label("Sidebar");
                        });

                    const MIN_PANE_WIDTH: f32 = 300.0;
                    let available_w = ui.available_width();
                    let min_thread_w = MIN_PANE_WIDTH.min((available_w * 0.5).max(160.0));
                    let max_thread_w = (available_w - MIN_PANE_WIDTH)
                        .min(available_w * 0.75)
                        .max(min_thread_w);
                    let default_thread_w = (available_w * 0.5).clamp(min_thread_w, max_thread_w);

                    let thread_resp = egui::Panel::right("thread_drawer_test")
                        .default_size(default_thread_w)
                        .min_size(min_thread_w)
                        .max_size(max_thread_w)
                        .show(ui, |ui| {
                            egui::Panel::bottom("thread_composer_test")
                                .frame(egui::Frame::new().inner_margin(Margin {
                                    left: 4,
                                    right: 4,
                                    top: 8,
                                    bottom: 4,
                                }))
                                .show(ui, |ui| {
                                    render_composer(
                                        ui,
                                        "thread_input_test",
                                        &mut thread_text,
                                        &mut thread_mention,
                                        "Reply in thread... (@ to mention, Ctrl+Enter or Shift+Enter for newline)",
                                        &[],
                                    );
                                });
                        });
                    thread_left = thread_resp.response.rect.left();

                    egui::CentralPanel::default().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.heading("# general");
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(
                                        "Shared workspace for humans and agents with a very long description",
                                    )
                                    .color(ui.visuals().weak_text_color()),
                                )
                                .truncate(),
                            );
                        });
                        ui.add(Separator::new());

                        let composer_resp = egui::Panel::bottom("channel_composer_test")
                            .frame(egui::Frame::new().inner_margin(Margin {
                                left: 4,
                                right: 4,
                                top: 8,
                                bottom: 4,
                            }))
                            .show(ui, |ui| {
                                render_composer(
                                    ui,
                                    "channel_input_test",
                                    &mut channel_text,
                                    &mut channel_mention,
                                    "Message #general (@ to mention, Ctrl+Enter or Shift+Enter for newline)",
                                    &[],
                                );
                            });
                        composer_right = composer_resp.response.rect.right();
                    });
                });
            }

            assert!(
                composer_right <= thread_left + 0.5,
                "at window width {screen_w}, channel composer right ({composer_right}) overflowed into thread pane left ({thread_left})"
            );
        }
    }

    #[test]
    fn composer_height_stabilizes_for_multiline_text() {
        let ctx = egui::Context::default();
        configure_style(&ctx);

        let mut mention = MentionState::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(500.0, 600.0),
            )),
            ..Default::default()
        };

        let samples = [
            "short message".to_string(),
            "This is a longer message that wraps across multiple lines inside the composer box so we can verify that the bottom panel settles cleanly without growing on every frame.".to_string(),
            (0..15).map(|i| format!("Line {i}: some content here")).collect::<Vec<_>>().join("\n"),
        ];

        for mut text in samples {
            let mut heights = Vec::new();
            for _ in 0..12 {
                let mut h = 0.0_f32;
                let _ = run_test_ui(&ctx, input.clone(), |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        let resp = egui::Panel::bottom("composer_stability_test")
                            .frame(egui::Frame::new().inner_margin(Margin {
                                left: 4,
                                right: 4,
                                top: 8,
                                bottom: 4,
                            }))
                            .show(ui, |ui| {
                                render_composer(
                                    ui,
                                    "composer_stability_input",
                                    &mut text,
                                    &mut mention,
                                    "Message #general",
                                    &[],
                                );
                            });
                        h = resp.response.rect.height();
                    });
                });
                heights.push(h);
            }

            let settled = heights[3];
            for (frame, &h) in heights.iter().enumerate().skip(4) {
                assert!(
                    (h - settled).abs() < 0.5,
                    "composer height kept drifting on frame {frame}: settled at {settled}, got {h} (all: {heights:?})"
                );
            }
            assert!(
                settled <= 200.0,
                "composer height should be capped by scroll area, got {settled}"
            );
        }
    }

    #[test]
    fn formats_watcher_pill_summary_for_all_states() {
        let off = watch::WatcherSnapshot::default();
        assert_eq!(watcher_pill_summary(&off).0, "Watcher: Off");

        let err = watch::WatcherSnapshot {
            last_error: Some("bad yaml".into()),
            ..Default::default()
        };
        assert_eq!(watcher_pill_summary(&err).0, "Watcher (err)");

        let mk_target = |name: &str, phase: TargetPhase| watch::WatchedTargetState {
            token_name: name.into(),
            identity_id: Some("id1".into()),
            handle: Some(name.into()),
            runner: Some("herdr".into()),
            harness: Some("claude".into()),
            phase,
        };

        let connected = watch::WatcherSnapshot {
            running: true,
            targets: vec![
                mk_target("claude", TargetPhase::Connected),
                mk_target("codex", TargetPhase::Connected),
            ],
            ..Default::default()
        };
        let (label, color, pulse) = watcher_pill_summary(&connected);
        assert_eq!(label, "Watcher (2)");
        assert_eq!(color, Color32::LIGHT_GREEN);
        assert!(pulse);

        let reconnecting = watch::WatcherSnapshot {
            running: true,
            targets: vec![mk_target("codex", TargetPhase::Reconnecting)],
            ..Default::default()
        };
        let (label, color, pulse) = watcher_pill_summary(&reconnecting);
        assert_eq!(label, "Watcher (0/1 • reconnecting)");
        assert_eq!(color, Color32::YELLOW);
        assert!(!pulse);

        let partial = watch::WatcherSnapshot {
            running: true,
            targets: vec![
                mk_target(
                    "claude",
                    TargetPhase::Working {
                        channel: "general".into(),
                    },
                ),
                mk_target("codex", TargetPhase::Reconnecting),
            ],
            ..Default::default()
        };
        let (label, color, pulse) = watcher_pill_summary(&partial);
        assert_eq!(label, "Watcher (1/2 • reconnecting)");
        assert_eq!(color, Color32::YELLOW);
        assert!(!pulse);

        let working = watch::WatcherSnapshot {
            running: true,
            targets: vec![
                mk_target(
                    "claude",
                    TargetPhase::Working {
                        channel: "general".into(),
                    },
                ),
                mk_target("codex", TargetPhase::Connected),
            ],
            ..Default::default()
        };
        let (label, _, pulse) = watcher_pill_summary(&working);
        assert_eq!(label, "Watcher (2 • working)");
        assert!(pulse);

        let blocked = watch::WatcherSnapshot {
            running: true,
            targets: vec![
                mk_target(
                    "claude",
                    TargetPhase::Blocked {
                        channel: "general".into(),
                    },
                ),
                mk_target(
                    "codex",
                    TargetPhase::Working {
                        channel: "general".into(),
                    },
                ),
            ],
            ..Default::default()
        };
        let (label, color, pulse) = watcher_pill_summary(&blocked);
        assert_eq!(label, "Watcher (2 • blocked)");
        assert_eq!(color, Color32::from_rgb(248, 113, 113));
        assert!(pulse);

        assert_eq!(
            format_workers_label(&["codex".into()], ActivityState::Working),
            "@codex is working..."
        );
        assert_eq!(
            format_workers_label(&["codex".into()], ActivityState::Blocked),
            "@codex is blocked — waiting for input"
        );
    }

    #[test]
    fn channel_description_input_is_multiline_and_validates_limit() {
        let ctx = egui::Context::default();
        configure_style(&ctx);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(520.0, 600.0),
            )),
            ..Default::default()
        };

        let mut desc = "Repo: ~/projects/relaypod\nFocus: watcher & UI".to_string();
        let mut valid = false;
        let mut box_height = 0.0_f32;
        let _ = run_test_ui(&ctx, input.clone(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.set_width(460.0);
                let top = ui.cursor().top();
                valid = render_channel_description_input(ui, "test_desc", &mut desc);
                box_height = ui.cursor().top() - top;
            });
        });
        assert!(valid);
        assert!(
            box_height >= 90.0,
            "expected spacious multiline description editor, got height {box_height}"
        );

        let mut too_long = "x".repeat(relaypod_core::store::MAX_CHANNEL_DESCRIPTION_LEN + 1);
        let mut over_valid = true;
        let _ = run_test_ui(&ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.set_width(460.0);
                over_valid = render_channel_description_input(ui, "test_desc_over", &mut too_long);
            });
        });
        assert!(!over_valid);

        assert_eq!(
            format_inline_channel_description("  Line 1 \n\n  Line 2  "),
            "Line 1 Line 2"
        );
    }

    #[test]
    fn focus_in_herdr_only_allowed_for_locally_watched_agents() {
        let local_worker = ActiveWorker {
            identity_id: "id-local".into(),
            handle: "codex-local".into(),
            channel_id: "ch-1".into(),
            thread_id: Some("t-1".into()),
            state: ActivityState::Blocked,
            pane_id: Some("w1:p1".into()),
            detail: Some("Approve command?".into()),
        };
        let remote_worker = ActiveWorker {
            identity_id: "id-remote".into(),
            handle: "claude-docker".into(),
            channel_id: "ch-1".into(),
            thread_id: Some("t-1".into()),
            state: ActivityState::Blocked,
            pane_id: Some("w2:p9".into()),
            detail: Some("Approve command?".into()),
        };
        let no_pane_worker = ActiveWorker {
            pane_id: None,
            ..local_worker.clone()
        };

        // No local watcher running (pure UI client) -> cannot focus any pane
        let idle_watcher = watch::WatcherSnapshot::default();
        assert!(!can_focus_worker_in_herdr(&idle_watcher, &local_worker));
        assert!(!can_focus_worker_in_herdr(&idle_watcher, &remote_worker));

        // Local watcher running with only id-local -> only id-local with pane_id can focus
        let local_watcher = watch::WatcherSnapshot {
            running: true,
            targets: vec![watch::WatchedTargetState {
                token_name: "codex-local".into(),
                identity_id: Some("id-local".into()),
                handle: Some("codex-local".into()),
                runner: Some("herdr".into()),
                harness: Some("codex".into()),
                phase: watch::TargetPhase::Blocked {
                    channel: "general".into(),
                },
            }],
            ..Default::default()
        };
        assert!(can_focus_worker_in_herdr(&local_watcher, &local_worker));
        assert!(!can_focus_worker_in_herdr(&local_watcher, &remote_worker));
        assert!(!can_focus_worker_in_herdr(&local_watcher, &no_pane_worker));
    }

    #[test]
    fn unacked_border_stroke_doubles_thickness_with_orange_color() {
        let dark = unacked_border_stroke(true, 1.0);
        assert_eq!(dark.width, 2.0);
        assert_eq!(dark.color, Color32::from_rgb(249, 115, 22));

        let light = unacked_border_stroke(false, 1.0);
        assert_eq!(light.width, 2.0);
        assert_eq!(light.color, Color32::from_rgb(234, 88, 12));

        let thick = unacked_border_stroke(true, 1.5);
        assert_eq!(thick.width, 3.0);
    }

    #[test]
    fn message_scroll_content_margin_reserves_scrollbar_gutter_and_border_padding() {
        let ctx = egui::Context::default();
        configure_style(&ctx);
        let mut margin = Margin::ZERO;
        let mut min_right = 0.0_f32;
        let _ = run_test_ui(&ctx, egui::RawInput::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let scroll = &ui.spacing().scroll;
                min_right = scroll.bar_width + scroll.bar_outer_margin + scroll.bar_inner_margin;
                margin = message_scroll_content_margin(ui);
            });
        });
        assert!(f32::from(margin.right) >= min_right);
        assert!(margin.left >= 2);
        assert!(margin.top >= 2);
        assert!(margin.bottom >= 2);
    }

    #[test]
    fn message_card_and_thread_bubble_paint_orange_border_when_unacked() {
        let msg = Message {
            id: "m1".into(),
            channel_id: "c1".into(),
            parent_id: None,
            author_id: "u1".into(),
            author_handle: "alice".into(),
            author_kind: IdentityKind::Human,
            body: "Hello world".into(),
            created_at: 1,
            reply_count: 1,
        };
        let watcher = watch::WatcherSnapshot::default();
        let has_orange_stroke = |shapes: &[egui::epaint::ClippedShape], expected: Stroke| {
            shapes.iter().any(|cs| match &cs.shape {
                egui::epaint::Shape::Rect(rect) => rect.stroke == expected,
                _ => false,
            })
        };

        // Channel card with un-acked thread reply (even if parent itself is not un-acked)
        // shows the orange double-thickness border.
        let ctx = egui::Context::default();
        configure_style(&ctx);
        let expected_dark = unacked_border_stroke(true, 1.0);
        let out_unacked_card = run_test_ui(&ctx, egui::RawInput::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                render_message_card(
                    ui,
                    &msg,
                    false,
                    &[],
                    &[],
                    CardUnreadState {
                        self_unacked: false,
                        thread_unread_count: 1,
                    },
                    &watcher,
                );
            });
        });
        assert!(has_orange_stroke(&out_unacked_card.shapes, expected_dark));

        let out_acked_card = run_test_ui(&ctx, egui::RawInput::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                render_message_card(
                    ui,
                    &msg,
                    false,
                    &[],
                    &[],
                    CardUnreadState {
                        self_unacked: false,
                        thread_unread_count: 0,
                    },
                    &watcher,
                );
            });
        });
        assert!(!has_orange_stroke(&out_acked_card.shapes, expected_dark));

        // Thread bubble shows orange double-thickness border iff that message is un-acked.
        let out_unacked_bubble = run_test_ui(&ctx, egui::RawInput::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                render_thread_bubble(ui, &msg, false, true);
            });
        });
        assert!(has_orange_stroke(&out_unacked_bubble.shapes, expected_dark));

        let out_acked_bubble = run_test_ui(&ctx, egui::RawInput::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                render_thread_bubble(ui, &msg, false, false);
            });
        });
        assert!(!has_orange_stroke(&out_acked_bubble.shapes, expected_dark));
    }

    #[test]
    fn right_clicking_message_card_keeps_context_menu_open_across_frames() {
        let ctx = egui::Context::default();
        configure_style(&ctx);
        let msg = Message {
            id: "m-ctx".into(),
            channel_id: "c1".into(),
            parent_id: None,
            author_id: "u1".into(),
            author_handle: "alice".into(),
            author_kind: IdentityKind::Human,
            body: "Right-click me".into(),
            created_at: 1,
            reply_count: 0,
        };
        let watcher = watch::WatcherSnapshot::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(500.0, 300.0));
        let click_pos = egui::pos2(60.0, 30.0);
        let mut popup_id = None;

        // Frame 1: press secondary button over the message card.
        run_test_ui(
            &ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                events: vec![
                    egui::Event::PointerMoved(click_pos),
                    egui::Event::PointerButton {
                        pos: click_pos,
                        button: egui::PointerButton::Secondary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    popup_id = Some(ui.make_persistent_id(("msg_card_ctx", &msg.id)));
                    render_message_card(
                        ui,
                        &msg,
                        true,
                        &[],
                        &[],
                        CardUnreadState {
                            self_unacked: false,
                            thread_unread_count: 0,
                        },
                        &watcher,
                    );
                });
            },
        );

        // Frame 2: release secondary button to complete secondary_clicked().
        run_test_ui(
            &ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                events: vec![
                    egui::Event::PointerMoved(click_pos),
                    egui::Event::PointerButton {
                        pos: click_pos,
                        button: egui::PointerButton::Secondary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    render_message_card(
                        ui,
                        &msg,
                        true,
                        &[],
                        &[],
                        CardUnreadState {
                            self_unacked: false,
                            thread_unread_count: 0,
                        },
                        &watcher,
                    );
                });
            },
        );

        let popup_id = popup_id.expect("popup id recorded");
        assert!(
            egui::Popup::is_id_open(&ctx, popup_id),
            "expected context menu to open on right-click"
        );

        // Frame 3: idle frame with no input — popup must stay open (not flash closed).
        run_test_ui(
            &ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    render_message_card(
                        ui,
                        &msg,
                        true,
                        &[],
                        &[],
                        CardUnreadState {
                            self_unacked: false,
                            thread_unread_count: 0,
                        },
                        &watcher,
                    );
                });
            },
        );
        assert!(
            egui::Popup::is_id_open(&ctx, popup_id),
            "expected context menu to remain open on subsequent frames"
        );
    }

    #[test]
    fn blocked_banner_wraps_long_summary_within_card_bounds() {
        let ctx = egui::Context::default();
        configure_style(&ctx);
        let msg = Message {
            id: "m-long-approval".into(),
            channel_id: "c1".into(),
            parent_id: None,
            author_id: "u1".into(),
            author_handle: "martek".into(),
            author_kind: IdentityKind::Human,
            body: "Check this".into(),
            created_at: 1,
            reply_count: 0,
        };
        let worker = ActiveWorker {
            identity_id: "agent-1".into(),
            handle: "marcin-mbp-agy".into(),
            channel_id: "c1".into(),
            thread_id: Some("m-long-approval".into()),
            state: ActivityState::Blocked,
            pane_id: None,
            detail: Some("full detail".into()),
        };
        let approval = ApprovalRequest {
            request_id: "req-1".into(),
            identity_id: "agent-1".into(),
            handle: "marcin-mbp-agy".into(),
            channel_id: "c1".into(),
            thread_id: Some("m-long-approval".into()),
            summary: "git -C /Users/martek/.relaypod/workspace/relaypod-reply-auto-ack remote -v; git -C /Users/martek/.relaypod/workspace/relaypod-reply-auto-ack status --short && cargo test --workspace".into(),
            detail: Some("full detail".into()),
        };
        let watcher = watch::WatcherSnapshot::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(480.0, 400.0));
        let mut content_right = 0.0_f32;

        run_test_ui(
            &ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    render_message_card(
                        ui,
                        &msg,
                        false,
                        std::slice::from_ref(&worker),
                        std::slice::from_ref(&approval),
                        CardUnreadState {
                            self_unacked: false,
                            thread_unread_count: 0,
                        },
                        &watcher,
                    );
                    content_right = ui.min_rect().right();
                });
            },
        );

        assert!(
            content_right <= screen.right() + 0.5,
            "expected blocked banner to wrap inside {screen:?}, got right edge {content_right}"
        );
    }

    #[test]
    fn message_search_state_debounces_and_drops_stale_responses() {
        let mut search = MessageSearchState::default();
        let t0 = Instant::now();

        search.open_and_focus();
        assert!(search.open);
        assert!(search.focus_input);

        // Typing starts debounce timer; command is not emitted before SEARCH_DEBOUNCE.
        search.query = "fts".to_string();
        search.mark_dirty(t0);
        assert!(search.is_searching());
        assert!(search.poll_command(t0, false).is_none());

        // Once debounce elapses, emits request 1.
        let t1 = t0 + SEARCH_DEBOUNCE;
        let cmd1 = search
            .poll_command(t1, false)
            .expect("expected debounced search command");
        let req1 = match cmd1 {
            ClientCommand::SearchMessages { request_id, query } => {
                assert_eq!(query.query, "fts");
                assert!(query.include_archived);
                request_id
            }
            other => panic!("unexpected command: {other:?}"),
        };

        // User refines query and forces immediate search (Enter) -> emits request 2.
        search.query = "fts5".to_string();
        search.include_archived = false;
        let cmd2 = search
            .poll_command(t1, true)
            .expect("expected forced search command");
        let req2 = match cmd2 {
            ClientCommand::SearchMessages { request_id, query } => {
                assert_eq!(query.query, "fts5");
                assert!(!query.include_archived);
                request_id
            }
            other => panic!("unexpected command: {other:?}"),
        };
        assert_ne!(req1, req2);

        let hit = |id: &str| SearchHit {
            message_id: id.into(),
            thread_id: id.into(),
            channel_id: "c1".into(),
            channel_name: "general".into(),
            channel_archived: false,
            author_handle: "alice".into(),
            author_kind: IdentityKind::Human,
            snippet: format!("**{id}**"),
            body: id.into(),
            created_at: 1,
        };

        // Stale response from req1 is ignored while req2 is in-flight.
        search.apply_result(req1, Ok(vec![hit("stale")]));
        assert!(search.hits.is_empty());
        assert!(search.is_searching());

        // Response from req2 populates hits and clears searching state.
        search.apply_result(req2, Ok(vec![hit("fresh")]));
        assert_eq!(search.hits.len(), 1);
        assert_eq!(search.hits[0].message_id, "fresh");
        assert!(!search.is_searching());

        // Clearing resets query, hits, and in-flight state.
        search.clear();
        assert!(search.query.is_empty());
        assert!(search.hits.is_empty());
        assert!(!search.is_searching());
    }
}
