//! UI 只交当前工作稿与来源。保存、另存、改名、回声导出和 ZIP 共用一次完整快照。
use super::*;
use serde::{Deserialize, Serialize};

// 同一进程内的写操作串行化；不持有此锁做编译、导出或 ZIP 压缩。
static PROJECT_IO: Mutex<()> = Mutex::new(());
pub(super) fn lock() -> std::sync::MutexGuard<'static, ()> {
    PROJECT_IO.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Clone, Serialize)]
pub(super) struct LocalSource {
    name: String,
    path: PathBuf,
    episode: String,
    episodes: Vec<String>,
    portable: bool,
    title: String,
    pub(super) startup: bool,
    // 首次另存只重链磁盘副本，前台及其撤销栈仍使用原相对路径；重开/切集后不再沿用。
    #[serde(skip)]
    draft_root: Option<PathBuf>,
}

pub(super) fn remember(app: &App, name: &str, path: &Path, b: &ProjectBundle, portable: bool) {
    remember_source(app, name, path, b, portable, None);
}

fn remember_source(
    app: &App,
    name: &str,
    path: &Path,
    b: &ProjectBundle,
    portable: bool,
    draft_root: Option<PathBuf>,
) {
    if let Ok(mut last) = app.last.lock() {
        last.local = Some(LocalSource {
            name: name.into(),
            path: path.into(),
            episode: b.episode.clone(),
            episodes: b.episodes.clone(),
            portable,
            title: b.doc.meta.name.clone(),
            startup: false,
            draft_root,
        });
    }
}

/// 排序不会切换前台剧本，也不能使另一个工程的打开状态被接管。
pub(super) fn directory_changed(app: &App, name: &str, b: &ProjectBundle) {
    if let Ok(mut last) = app.last.lock() {
        if let Some(s) = last
            .local
            .as_mut()
            .filter(|s| !s.portable && s.name == name)
        {
            s.episodes.clone_from(&b.episodes);
            if !b.docs.contains_key(&s.episode) {
                s.episode.clone_from(&b.episode);
                s.draft_root = None;
                last.doc = Some(b.doc.clone());
            }
        }
    }
}

pub(super) fn forget(app: &App, name: &str) {
    if let Ok(mut last) = app.last.lock() {
        if last
            .local
            .as_ref()
            .is_some_and(|s| !s.portable && s.name == name)
        {
            last.local = None;
        }
    }
}

#[derive(Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Intent {
    #[default]
    Save,
    Copy,
    CreateIndependent,
    Rename,
    AddEpisode,
    Inspect,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Context {
    action: Intent,
    project_name: String,
    portable_path: String,
    origin_path: String,
    episode: String,
    episodes: Vec<String>,
    new_episode: String,
    fork: bool,
    overwrite: bool,
    overwrite_revision: String,
}

pub(super) fn echo_bundle(
    text: &str,
    source: &str,
    episode: Option<&str>,
) -> Result<ProjectBundle, String> {
    let (selected, docs) = rgpj::import_rgpj_bundle(text, source, episode)?;
    validate_order(&selected.episodes)?;
    Ok(ProjectBundle {
        doc: selected.doc,
        episode: selected.episode,
        episodes: selected.episodes,
        docs,
        manifest: vec![],
    })
}

fn checked_local(app: &App, name: &str) -> Result<(PathBuf, PathBuf), String> {
    if name.is_empty() || name != safe_name(name) {
        return Err("本机工程名无效".into());
    }
    let (root, path) = project_source_path(&app.projects, name);
    let base = canonical(&app.projects).ok_or("工程目录不可用")?;
    let file = canonical(&path).ok_or("原工程已移动或改名，请重新打开")?;
    if !file.starts_with(&base)
        || file.strip_prefix(&base).ok() != path.strip_prefix(&app.projects).ok()
    {
        return Err("原工程路径不在本机工程库内".into());
    }
    Ok((root, path))
}

// 仅允许已打开过的外部源，不信任请求中的任意文件路径。
fn source_bundle(app: &App, c: &Context) -> Result<Option<(ProjectBundle, PathBuf)>, String> {
    if !c.portable_path.is_empty() {
        let path = canonical(Path::new(&c.portable_path)).ok_or("便携工程已移动，请重新打开")?;
        let opened = app.last.lock().ok().and_then(|s| s.local.clone());
        if !opened.is_some_and(|s| s.portable && canonical(&s.path).as_ref() == Some(&path)) {
            return Err("便携工程来源已变化，请重新打开".into());
        }
        let root = path.parent().ok_or("工程文件夹不存在")?.to_owned();
        let bytes = fs::read(&path).map_err(|e| e.to_string())?;
        let mut b = parse_project_bundle(&decode_emproject_container(&bytes)?)?;
        let manifest = b.manifest.clone();
        let res = emproject_v3::auto_resolve_bundle(&mut b, &manifest, Some(&root), true);
        emproject_v3::register_resolved(app, &res);
        return Ok(Some((b, root)));
    }
    if !c.project_name.is_empty() {
        let (root, _) = checked_local(app, &c.project_name)?;
        let bundle = load_project_bundle(&app.projects, &c.project_name, None)?;
        // 只接受 Rust 从此前打开/保存取得的目录，不允许客户端任意指定基准路径。
        let draft_root = app.last.lock().ok().and_then(|last| {
            last.local
                .as_ref()
                .filter(|s| !s.portable && s.name == c.project_name && s.episode == c.episode)
                .and_then(|s| s.draft_root.clone())
        });
        if draft_root.as_ref().is_some_and(|p| !p.is_dir()) {
            return Err("编辑中的素材目录已移动，请重新打开工程再定位素材".into());
        }
        return Ok(Some((bundle, draft_root.unwrap_or(root))));
    }
    if !c.origin_path.is_empty() {
        let path = canonical(Path::new(&c.origin_path)).ok_or("原回声工程不存在，已停止操作")?;
        let opened = app.rgpj.lock().ok().and_then(|g| g.clone());
        if opened.is_none_or(|s| canonical(Path::new(&s.source_path)).as_ref() != Some(&path)) {
            return Err("回声工程来源已变化，请重新打开".into());
        }
        let root = path.parent().ok_or("回声工程目录已失效")?.to_owned();
        let text = fs::read_to_string(path).map_err(|e| format!("读取回声工程失败：{e}"))?;
        let bundle = echo_bundle(&text, &c.origin_path, None)?;
        return Ok(Some((bundle, root)));
    }
    Ok(None)
}

fn context(app: &App, req: &Value) -> Result<Context, String> {
    let mut c = Context::deserialize(req).map_err(|e| format!("工程参数错误：{e}"))?;
    validate_order(&c.episodes)?;
    if [&c.project_name, &c.origin_path, &c.portable_path]
        .into_iter()
        .filter(|s| !s.is_empty())
        .count()
        > 1
    {
        return Err("工程来源冲突，请重新打开".into());
    }
    if !c.project_name.is_empty() {
        if let Some(raw) = req["mediaSource"].as_str().filter(|s| !s.is_empty()) {
            let (_, expected) = checked_local(app, &c.project_name)?;
            if canonical(&expected) != canonical(Path::new(raw)) {
                return Err("工程与素材来源不匹配，请重新打开".into());
            }
        }
    }
    // 兼容老客户端的 mediaSource / source。只认真实的库内工程路径，不能用导出标题猜源文件。
    if c.project_name.is_empty() && c.portable_path.is_empty() && c.origin_path.is_empty() {
        if let Some(raw) = req["mediaSource"]
            .as_str()
            .or_else(|| req["source"].as_str())
            .filter(|s| !s.is_empty())
        {
            let src = Path::new(raw);
            if req.get("mediaSource").is_some()
                && src.file_name().is_some_and(|f| f == "project.json")
            {
                let root = src.parent().and_then(canonical).ok_or("素材来源已失效")?;
                if app
                    .current_root
                    .lock()
                    .ok()
                    .and_then(|g| g.clone())
                    .as_ref()
                    != Some(&root)
                {
                    return Err("工程来源已变化，请重新打开后再保存".into());
                }
                if root.parent() == canonical(&app.projects).as_deref() {
                    c.project_name = root
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                }
            }
            if src
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("emprojects"))
            {
                if src.parent().and_then(canonical) == canonical(&app.projects) {
                    c.project_name = project_file_stem(raw);
                } else {
                    c.portable_path = raw.to_owned();
                }
            } else if src
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("rgpj"))
            {
                c.origin_path = raw.to_owned();
            }
        }
    }
    Ok(c)
}

fn overlay(app: &App, c: &Context, doc: ProjectDoc) -> Result<ProjectBundle, String> {
    overlay_from(app, c, doc, source_bundle(app, c)?)
}

fn overlay_from(
    app: &App,
    c: &Context,
    doc: ProjectDoc,
    base: Option<(ProjectBundle, PathBuf)>,
) -> Result<ProjectBundle, String> {
    let Some((mut b, root)) = base else {
        let ep = if c.episode.is_empty() {
            DEFAULT_EPISODE
        } else {
            &c.episode
        };
        if !c.episodes.is_empty() && (c.episodes.len() != 1 || c.episodes[0] != ep) {
            return Err("缺少完整工程来源，不能只写当前剧本".into());
        }
        validate_order(&[ep.to_string()])?;
        return Ok(ProjectBundle::single(doc, ep));
    };
    if !c.episodes.is_empty() && c.episodes != b.episodes {
        return Err("剧本目录已变化，请重新打开工程，未写入任何内容".into());
    }
    if !c.episode.is_empty() {
        b.select(&c.episode)?;
    }
    let outside = canonical(&root) != canonical(&app.projects);
    let doc = if outside {
        relink::linked_copy_at(app, &doc, Some(&root))?
    } else {
        doc
    };
    for (ep, part) in &mut b.docs {
        if *ep == b.episode {
            *part = doc.clone();
            continue;
        }
        // 共享区以当前稿为准；绝不把当前集的独立编排或草稿复制给别集。
        let marker = media_links::WORKSPACE;
        let workspace = part
            .meta
            .describe
            .rsplit_once(marker)
            .map(|(_, raw)| raw.to_owned());
        part.meta = doc.meta.clone();
        if let Some((prefix, _)) = part.meta.describe.rsplit_once(marker) {
            part.meta.describe = prefix.into();
        }
        if let Some(raw) = workspace {
            part.meta.describe.push_str(marker);
            part.meta.describe.push_str(&raw);
        }
        part.config.clone_from(&doc.config);
        part.chars.clone_from(&doc.chars);
        part.media.clone_from(&doc.media);
        part.portraits.clone_from(&doc.portraits);
        if outside {
            relink::register(app, part);
            *part = relink::linked_copy_at(app, part, Some(&root))?;
        }
    }
    b.doc = doc;
    Ok(b)
}

pub(super) fn snapshot(app: &App, req: &Value, doc: ProjectDoc) -> Result<ProjectBundle, String> {
    let _guard = lock();
    let mut c = context(app, req)?;
    // 兼容只发 doc 的旧导出入口。只能复用之前确实打开过的来源和集，绝不按标题搜索磁盘。
    if req.get("episode").is_none()
        && req.get("episodes").is_none()
        && c.project_name.is_empty()
        && c.origin_path.is_empty()
        && c.portable_path.is_empty()
    {
        let last = app.last.lock().map_err(|_| "工程快照不可用")?;
        if let Some(s) = last.local.as_ref().filter(|s| s.title == doc.meta.name) {
            if s.portable {
                c.portable_path = s.path.to_string_lossy().into_owned();
            } else {
                c.project_name = s.name.clone();
            }
            c.episode = s.episode.clone();
            c.episodes = s.episodes.clone();
        } else if last.local.is_none()
            && last
                .doc
                .as_ref()
                .is_some_and(|d| d.meta.name == doc.meta.name)
        {
            drop(last);
            if let Some(s) = app.rgpj.lock().ok().and_then(|g| g.clone()) {
                c.origin_path = s.source_path;
                c.episode = s.episode;
                c.episodes = s.episodes;
            }
        }
    }
    overlay(app, &c, doc)
}

/// 只有 CLI 启动参数可以绑定外部源；MCP 工具参数不能自行传路径读文件。
pub(super) fn tool_copy(
    app: &App,
    doc: ProjectDoc,
    source: Option<(PathBuf, Option<String>)>,
) -> Result<ProjectBundle, String> {
    let Some((path, episode)) = source else {
        return snapshot(app, &Value::Object(Default::default()), doc);
    };
    let _guard = lock();
    let bytes = fs::read(&path).map_err(|e| format!("无法读取原工程：{e}"))?;
    let src = path.to_string_lossy();
    let b = match project_kind_name(&bytes, &src) {
        "emprojects" => parse_project_bundle(&decode_emproject_container(&bytes)?)?,
        "rgpj" => echo_bundle(
            std::str::from_utf8(&bytes).map_err(|_| "原工程不是 UTF-8")?,
            &src,
            episode.as_deref(),
        )?,
        _ => return Err("无法确认原工程格式，已停止另存".into()),
    };
    let c = Context {
        episode: episode.unwrap_or_default(),
        ..Default::default()
    };
    let root = path.parent().ok_or("找不到原工程目录")?.to_owned();
    overlay_from(app, &c, doc, Some((b, root)))
}

fn occupied(dir: &Path, name: &str) -> bool {
    emproject_path(dir, name).exists() || dir.join(safe_name(name)).join("project.json").is_file()
}

/// 示例是新工作稿，不是同名已有项目。给出可用标题，真正保存时仍在锁内检查碰撞。
pub(super) fn sample(app: &App) -> ProjectDoc {
    let mut doc = kproject::sample_doc();
    if occupied(&app.projects, &doc.meta.name) {
        let base: String = doc.meta.name.chars().take(52).collect();
        for n in 2..=1000 {
            let title = format!("{base}-{n}");
            if !occupied(&app.projects, &title) {
                doc.meta.name = title;
                break;
            }
        }
    }
    doc
}

/// 后缀计入 safe_name 的 64 字符上限；旧文件夹工程也占用名称。
fn free_copy_name(dir: &Path, base: &str) -> Result<String, String> {
    for i in 1..=10_000 {
        let suffix = if i == 1 {
            "-副本".to_owned()
        } else {
            format!("-副本-{i}")
        };
        let prefix: String = base.chars().take(64 - suffix.chars().count()).collect();
        let candidate = format!("{}{suffix}", prefix.trim_end_matches('-'));
        if !occupied(dir, &candidate) {
            return Ok(candidate);
        }
    }
    Err("同名副本过多，请换个工程名".into())
}

pub(super) enum SaveError {
    NameConflict(Value),
    Other(String),
}
impl From<String> for SaveError {
    fn from(message: String) -> Self {
        Self::Other(message)
    }
}
impl From<&str> for SaveError {
    fn from(message: &str) -> Self {
        Self::Other(message.into())
    }
}

pub(super) fn save(app: &App, req: &Value) -> Result<Value, SaveError> {
    // A new example never inherits the active document's paths, episodes or
    // overwrite permission. An older server rejects this unrecognized intent.
    if req["action"] == "createIndependent"
        && req.as_object().is_some_and(|fields| {
            fields
                .keys()
                .any(|k| !matches!(k.as_str(), "action" | "name" | "doc"))
        })
    {
        return Err("独立新建只接收工程名和一份新稿，不能带入原工程或覆盖选项".into());
    }
    let mut c = context(app, req)?;
    let raw = req["name"].as_str().unwrap_or_default().trim();
    let name = safe_name(raw);
    if raw.is_empty() || name.starts_with('.') || (name == "未命名工程" && raw != name) {
        return Err("请换一个有效的工程名".into());
    }
    let fork = c.fork;
    let name = if fork {
        if c.action != Intent::AddEpisode {
            c.action = Intent::Copy;
        }
        free_copy_name(&app.projects, &name)?
    } else {
        name
    };
    let occupied = occupied(&app.projects, &name);
    if c.action == Intent::Inspect {
        return Ok(json!({"ok":true,"name":name,"exists":occupied}));
    }
    let mut doc: ProjectDoc =
        ProjectDoc::deserialize(&req["doc"]).map_err(|e| format!("工程数据无效：{e}"))?;
    if c.action == Intent::CreateIndependent {
        if name != raw {
            return Err("请用不超过 64 个汉字、字母、数字或常用分隔符命名工程".into());
        }
        if occupied {
            return Err(SaveError::NameConflict(json!({
                "code":"E_CONFLICT","reason":"nameOccupied","message":"同名工程已存在，请换一个名字",
                "name":name,"copyName":free_copy_name(&app.projects,&name)?
            })));
        }
        doc.meta.name.clone_from(&name);
        let bundle = ProjectBundle::single(doc, DEFAULT_EPISODE);
        let bytes = bundle.encode(None, None)?;
        let dest = emproject_path(&app.projects, &name);
        // Do not rebind the current editor, .rgpj or portable project. The
        // exclusive publish also protects against another process winning a race.
        publish_new(&app.projects, &dest, &bytes)?;
        return Ok(json!({"ok":true,"name":name,"path":dest.to_string_lossy(),
                         "episode":bundle.episode,"episodes":bundle.episodes,"bundle":true}));
    }
    // 未升级的保存请求仍要保留目标已存在的其他集；显式另存绝不与目标混合。
    if req.get("action").is_none()
        && c.project_name.is_empty()
        && c.origin_path.is_empty()
        && c.portable_path.is_empty()
        && occupied
    {
        c.project_name = name.clone();
    }
    if req.get("action").is_none() && !c.project_name.is_empty() && c.project_name != name {
        c.action = Intent::Copy;
    }
    let local = !c.project_name.is_empty() && c.portable_path.is_empty();
    let same = local && c.project_name == name;
    let conflict = occupied && (!same || c.action == Intent::Copy);
    if conflict && !c.overwrite {
        let dest = emproject_path(&app.projects, &name);
        let revision = if dest.is_file() && !dest.is_symlink() {
            fs::read(&dest).ok().map(|raw| file_revision(&raw))
        } else {
            None
        };
        return Err(SaveError::NameConflict(json!({
            "code":"E_CONFLICT", "reason":"nameOccupied", "message":"同名工程已存在",
            "name":name, "copyName":free_copy_name(&app.projects,&name)?, "revision":revision
        })));
    }
    if c.overwrite {
        if !conflict
            || c.overwrite_revision.is_empty()
            || fork
            || emproject_path(&app.projects, &name).is_symlink()
        {
            return Err("覆盖目标已变化或尚未确认，请重新保存".into());
        }
        // 选择覆盖是另存到用户明确选中的目标，不同时删除另一个来源工程。
        if c.action != Intent::AddEpisode {
            c.action = Intent::Copy;
        }
    }
    let rename = c.action == Intent::Rename && local && !same;
    if local && !same && !fork && !matches!(c.action, Intent::Copy | Intent::Rename) {
        return Err("工程名称已改变，请明确选择改名或另存为".into());
    }
    if fork || matches!(c.action, Intent::Rename | Intent::Copy) {
        doc.meta.name = if fork { name.clone() } else { raw.into() };
    }
    let base = source_bundle(app, &c)?;
    let draft_root = base
        .as_ref()
        .map(|(_, p)| p.clone())
        .filter(|p| canonical(p) != canonical(&app.projects));
    let mut b = overlay_from(app, &c, doc, base)?;
    if c.action == Intent::AddEpisode {
        let ep = c.new_episode.trim().to_owned();
        let mut next = b.doc.clone();
        next.rgl = format!("#s {ep}\n");
        next.overrides = Default::default();
        if let Some((prefix, _)) = next.meta.describe.rsplit_once(media_links::WORKSPACE) {
            next.meta.describe = prefix.into();
        }
        b.episodes.push(ep.clone());
        validate_order(&b.episodes)?;
        b.docs.insert(ep.clone(), next);
        b.select(&ep)?;
    }
    let bytes = b.encode(Some(&app.projects), Some(&b.manifest))?;
    let path = if rename {
        let (_, old) = checked_local(app, &c.project_name)?;
        if old != emproject_path(&app.projects, &c.project_name)
            || app
                .projects
                .join(&c.project_name)
                .join("project.json")
                .exists()
        {
            return Err("旧版文件夹工程请先另存为，原目录和素材不会被删除".into());
        }
        rename_project_atomic(&app.projects, &c.project_name, &name, &bytes)?
    } else if fork {
        let dest = emproject_path(&app.projects, &name);
        publish_new(&app.projects, &dest, &bytes)?;
        dest.to_string_lossy().into_owned()
    } else {
        write_checked(
            &app.projects,
            &name,
            &bytes,
            c.overwrite.then_some(c.overwrite_revision.as_str()),
        )?
    };
    for d in b.docs.values() {
        relink::register(app, d);
    }
    if fork || matches!(c.action, Intent::Copy | Intent::Rename) {
        if let Ok(mut source) = app.rgpj.lock() {
            *source = None;
        }
    }
    remember_source(app, &name, Path::new(&path), &b, false, draft_root);
    Ok(
        json!({"ok":true,"path":path,"name":name,"title":b.doc.meta.name,"episode":b.episode,"episodes":b.episodes,"bundle":true,
        "detached":fork || matches!(c.action,Intent::Copy|Intent::Rename),"renamedFrom":rename.then_some(c.project_name)}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_example_never_takes_over_the_open_project() {
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("mw-example-{}-{id}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let mut current = kproject::sample_doc();
        current.meta.name = "原工程".into();
        let source = ProjectBundle::single(current.clone(), "原剧本");
        let path = emproject_path(&dir, "原工程");
        let original = source.encode(None, None).unwrap();
        fs::write(&path, &original).unwrap();
        let app = App {
            frontend: PathBuf::new(),
            projects: dir.clone(),
            last: Mutex::new(mcp::Snapshot::new(Some(current.clone()))),
            preview: Default::default(),
            asset_roots: Default::default(),
            source_files: Default::default(),
            search_roots: Vec::new(),
            current_root: Mutex::new(Some(dir.clone())),
            rgpj: Mutex::new(Some(RgpjState {
                source_path: "以前的工程.rgpj".into(),
                episode: "旧剧本".into(),
                episodes: vec!["旧剧本".into()],
            })),
            started: Instant::now(),
        };
        remember(&app, "原工程", &path, &source, true);
        let mut example = kproject::sample_doc();
        example.rgl = "[小白]:雪落了。".into();
        let req = json!({"action":"createIndependent","name":"雪岭","doc":example});
        for (key, value) in [
            ("fork", json!(true)),
            ("overwrite", json!(true)),
            ("overwriteRevision", json!("x")),
            ("mediaSource", json!(path)),
            ("originPath", json!("以前的工程.rgpj")),
            ("portablePath", json!(path)),
            ("projectName", json!("原工程")),
            ("source", json!(path)),
            ("episodes", json!(["独白", "终幕"])),
        ] {
            let mut bad = req.clone();
            bad[key] = value;
            assert!(
                matches!(save(&app, &bad), Err(SaveError::Other(_))),
                "{key}"
            );
        }
        let dest = emproject_path(&dir, "雪岭");
        assert!(!dest.exists());
        assert!(save(&app, &req).is_ok());
        let first = fs::read(&dest).unwrap();
        let reopened = load_project_bundle(&dir, "雪岭", None).unwrap();
        assert_eq!(reopened.doc.rgl, example.rgl);
        assert_eq!(reopened.doc.meta.name, "雪岭");
        assert_eq!(reopened.episodes.len(), 1);
        let mut duplicate = req;
        duplicate["doc"]["rgl"] = json!("不应覆盖");
        assert!(matches!(
            save(&app, &duplicate),
            Err(SaveError::NameConflict(_))
        ));
        assert_eq!(fs::read(&dest).unwrap(), first);
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(
            app.last.lock().unwrap().doc.as_ref().unwrap().meta.name,
            "原工程"
        );
        assert_eq!(app.rgpj.lock().unwrap().as_ref().unwrap().episode, "旧剧本");
        assert_eq!(app.current_root.lock().unwrap().as_ref(), Some(&dir));
        let next = snapshot(&app, &json!({"portablePath":path}), current).unwrap();
        assert_eq!(next.episode, "原剧本");
        fs::remove_file(dest).unwrap();
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
