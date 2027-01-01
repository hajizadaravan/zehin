// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a notes folder gets on its first day: named places, and a sentence in
//! each note that says what it is for. Those sentences speak to a person, so
//! they are neither rules nor answers for an agent.
use crate::{Roles, private, write_atomic};
use serde_json::{Map, Value, json};
use std::{
    fs,
    io::{self, Write},
    path::Path,
};
use zehin_core::{Vault, fold};

struct Words {
    about: [&'static str; 2],
    rules: [&'static str; 2],
    tasks: [&'static str; 2],
    guide: [&'static str; 2],
    projects: &'static str,
    knowledge: &'static str,
    people: &'static str,
    daily: &'static str,
    inbox: &'static str,
    templates: &'static str,
    archive: &'static str,
    open: &'static str,
    called: &'static str,
}

const EN: Words = Words {
    about: [
        "About me",
        "Who you are, in a few lines: what to call you, what you do, what matters to you. Agents read this note at the start of every session. Replace this text with your own.",
    ],
    rules: [
        "Rules",
        "What agents must always or never do, one rule per line, such as: never send an e-mail without asking me. This is for all your work. A rule for one project goes into a note with the same name in the folder of that project.",
    ],
    tasks: [
        "Tasks",
        "What you have to do outside your projects, and what agents want to ask you. Tick what is done.",
    ],
    guide: [
        "Start here",
        "\
You can write anywhere. These places help you and your agents find things again.

- [[About me]]: who you are. Agents read it first.
- [[Rules]]: what agents must always or never do.
- [[Tasks]]: what you have to do outside your projects, and questions waiting for you.
- **Projects**: everything that has an end, also a trip or an exam. Each one has its own folder for its note, rules, prices, calls and files.
- **Knowledge**: what stays useful after a project or in several of them. Lessons, instructions, recipes, books, comparisons, ideas for later. One note for each subject.
- **People**: one note for each person.
- **Daily**: what was done, day by day.
- **Inbox**: thoughts that have no place yet.
- **Templates**: empty forms to copy.
- **Archive**: finished projects, moved here with everything in them.

Three habits keep it in order:

1. A fact is written in one place. Other notes link to it.
2. A number that keeps changing is corrected where it stands. A decision that changes is crossed out, and the new one is written below it.
3. Your own word counts more than what an agent concluded.

You can rename the folders. Write the new names into `.zehin/memory.json`, and delete this note when you no longer need it.",
    ],
    projects: "Projects",
    knowledge: "Knowledge",
    people: "People",
    daily: "Daily",
    inbox: "Inbox",
    templates: "Templates",
    archive: "Archive",
    open: "Open",
    called: "Call me {}.",
};

const AZ: Words = Words {
    about: [
        "Haqqımda",
        "Bir neçə sətirlə özün haqqında yaz: sənə necə müraciət edilsin, nə işlə məşğulsan, nə vacibdir. Agentlər hər söhbətin əvvəlində bu qeydi oxuyur. Bu mətni silib özününkünü yaz.",
    ],
    rules: [
        "Qaydalar",
        "Agentlər nəyi həmişə etməlidir, nəyi heç vaxt etməməlidir. Hər qayda bir sətirdir, məsələn: məndən soruşmadan e-poçt göndərmə. Bura bütün işlərə aid qaydalar yazılır. Bir layihənin qaydası həmin layihənin qovluğunda, eyni adlı qeyddə olur.",
    ],
    tasks: [
        "Tapşırıqlar",
        "Layihələrdən kənar görüləcək işlər və agentlərin sənə sualları. Bitəni işarələ.",
    ],
    guide: [
        "Buradan başla",
        "\
İstədiyin yerdə yaza bilərsən. Bu yerlər yazdıqlarını sonra asan tapmaq üçündür.

- [[Haqqımda]]: sən kimsən. Agentlər əvvəl bunu oxuyur.
- [[Qaydalar]]: agentlər nəyi həmişə etməli, nəyi heç vaxt etməməlidir.
- [[Tapşırıqlar]]: layihələrdən kənar işlər və səndən cavab gözləyən suallar.
- **Layihələr**: sonu olan hər iş, səfər və imtahan da. Hər birinin öz qovluğu var: qeydi, qaydaları, qiymətləri, danışıqları və faylları orada olur.
- **Biliklər**: layihə bitəndən sonra da, ya da bir neçə layihədə lazım olan şeylər. Öyrəndiklərin, təlimatlar, reseptlər, kitablar, müqayisələr, sonraya saxladığın fikirlər. Hər mövzuya bir qeyd.
- **Adamlar**: hər adama bir qeyd.
- **Gündəlik**: hansı gün nə edilib.
- **Gələnlər**: hələ yeri bilinməyən fikirlər.
- **Şablonlar**: surətini çıxarıb dolduracağın boş formalar.
- **Arxiv**: bitmiş layihələr, içindəki hər şeylə birlikdə.

Səliqə üçün üç vərdiş bəsdir:

1. Hər məlumat bir yerdə yazılır. Başqa qeydlər ona keçid verir.
2. Tez-tez dəyişən rəqəm elə yerindəcə düzəldilir. Dəyişən qərarın üstündən xətt çəkilir, yenisi aşağıda yazılır.
3. Sənin sözün agentin gəldiyi nəticədən üstündür.

Qovluqların adını dəyişə bilərsən. Yeni adları `.zehin/memory.json` faylına yaz. Bu qeyd lazım olmayanda sil.",
    ],
    projects: "Layihələr",
    knowledge: "Biliklər",
    people: "Adamlar",
    daily: "Gündəlik",
    inbox: "Gələnlər",
    templates: "Şablonlar",
    archive: "Arxiv",
    open: "Açıq işlər",
    called: "Mənə belə müraciət et: {}.",
};

/// The note that explains the places.
pub fn guide(language: &str) -> String {
    format!("{}.md", words(language).guide[0])
}

fn words(language: &str) -> &'static Words {
    if language.to_lowercase().starts_with("az") {
        &AZ
    } else {
        &EN
    }
}

/// Whether a line is one of ours that explains a place.
pub fn explains(line: &str) -> bool {
    let line = line.trim();
    !line.is_empty()
        && [&EN, &AZ].into_iter().any(|w| {
            [w.about[1], w.rules[1], w.tasks[1]].contains(&line)
                || w.guide[1].lines().any(|l| l == line)
        })
}

/// What the owner already said about themselves.
#[derive(Default)]
pub struct Answers {
    pub name: String,
    pub projects: Vec<String>,
    pub rules: Vec<String>,
}

#[derive(Default)]
pub struct Start {
    /// The folder is there but empty, or not there at all.
    pub fresh: bool,
    pub roles: Roles,
    pub folders: Vec<String>,
    pub files: Vec<(String, String)>,
}

// The name without a number or a picture in front of it.
fn plain(name: &str) -> String {
    let name = name.strip_suffix(".md").unwrap_or(name);
    let name = name.trim_start_matches(|c: char| !c.is_alphabetic());
    fold(name).replace(['-', '_'], " ").trim().to_owned()
}

// What people call these places elsewhere. `fold` turns ə into e and ş into s.
const KNOWN: [(&str, &[&str]); 10] = [
    ("about", &["about me", "about", "haqqimda", "hakkimda"]),
    ("rules", &["rules", "qaydalar", "kurallar"]),
    (
        "tasks",
        &["tasks", "todo", "to do", "tapsiriqlar", "gorevler"],
    ),
    ("projects", &["projects", "layiheler", "projeler"]),
    (
        "knowledge",
        &["knowledge", "knowledge base", "bilikler", "bilgiler"],
    ),
    (
        "people",
        &["people", "contacts", "adamlar", "insanlar", "kisiler"],
    ),
    (
        "daily",
        &["daily", "daily notes", "journal", "gundelik", "gunluk"],
    ),
    ("inbox", &["inbox", "gelenler", "gelen kutusu"]),
    ("templates", &["templates", "sablonlar"]),
    ("archive", &["archive", "archives", "arxiv", "arsiv"]),
];

fn known(vault: &Vault, role: &str) -> Option<String> {
    let names = KNOWN.iter().find(|(r, _)| *r == role)?.1;
    let note = matches!(role, "about" | "rules" | "tasks");
    let top = vault.entries().iter().filter(|e| {
        e.is_dir != note
            && e.path.parent().is_some_and(|p| p.as_os_str().is_empty())
            && (e.is_dir || e.path.extension().is_some_and(|x| x == "md"))
    });
    let found = top
        .filter_map(|e| e.path.to_str())
        .filter_map(|name| Some((names.iter().position(|n| *n == plain(name))?, name)));
    found.min().map(|(_, name)| name.to_owned())
}

// The daily folder somebody chose in Obsidian, if its notes have our names.
fn obsidian_days(root: &Path) -> Option<String> {
    let text = fs::read_to_string(root.join(".obsidian/daily-notes.json")).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    let format = value["format"].as_str().unwrap_or_default();
    let folder = value["folder"].as_str()?.trim_matches('/');
    (matches!(format, "" | "YYYY-MM-DD") && !folder.is_empty()).then(|| folder.to_owned())
}

// The name of the file is the title, so the text does not repeat it.
fn note([_, text]: [&str; 2], lines: &[String]) -> String {
    let list = lines.iter().map(|l| format!("- {l}\n")).collect::<String>();
    format!("{text}\n\n{list}")
}

// A name from a form can hold a sign no file may have.
fn file_name(name: &str) -> String {
    let name = name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], " ");
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = name.trim_matches(['.', ' ']);
    name.chars().take(80).collect::<String>().trim().to_owned()
}

/// What this folder lacks. Somebody's own folders are found by their names,
/// and nothing in them is moved or renamed.
pub fn plan(root: &Path, language: &str, answers: &Answers) -> io::Result<Start> {
    let vault = match root.is_dir() {
        true => Some(Vault::open(root)?),
        false => None,
    };
    let mut start = Start {
        fresh: vault.as_ref().is_none_or(|v| v.entries().is_empty()),
        ..Start::default()
    };
    let w = words(language);
    let settings = root.join(".zehin/memory.json");
    let mut roles = Roles::default();
    let written = settings.exists();
    if written {
        roles = crate::load(&settings)?
    } else {
        let name = |role: &str, ours: String| {
            let found = vault.as_ref().and_then(|v| known(v, role));
            found.unwrap_or(ours)
        };
        roles.about = vec![name("about", format!("{}.md", w.about[0]))];
        roles.rules = vec![name("rules", format!("{}.md", w.rules[0]))];
        roles.project_rules = roles.rules.clone();
        roles.tasks = name("tasks", format!("{}.md", w.tasks[0]));
        roles.projects = name("projects", w.projects.into());
        roles.knowledge = name("knowledge", w.knowledge.into());
        roles.people = name("people", w.people.into());
        roles.daily = obsidian_days(root).unwrap_or_else(|| name("daily", w.daily.into()));
        roles.inbox = name("inbox", w.inbox.into());
        roles.templates = name("templates", w.templates.into());
        roles.archive = name("archive", w.archive.into());
        roles.open_label = w.open.into();
        let own = changed(&roles);
        if !own.is_empty() {
            let mut all = Map::from_iter([("version".to_owned(), json!(1))]);
            all.extend(own);
            let text = serde_json::to_string_pretty(&all)? + "\n";
            start.files.push((".zehin/memory.json".into(), text))
        }
    }
    let mut add = |path: &str, text: String| {
        if !path.is_empty() && !root.join(path).exists() {
            start.files.push((path.into(), text))
        }
    };
    let name = answers.name.split_whitespace().collect::<Vec<_>>();
    let called = match name.is_empty() {
        true => vec![],
        false => vec![w.called.replace("{}", &name.join(" "))],
    };
    let first = |list: &[String]| list.first().cloned().unwrap_or_default();
    add(&first(&roles.about), note(w.about, &called));
    add(&first(&roles.rules), note(w.rules, &answers.rules));
    for project in &answers.projects {
        let name = file_name(project);
        if !name.is_empty() && !roles.projects.is_empty() {
            let dir = format!("{}/{name}", roles.projects);
            if !root.join(format!("{dir}.md")).exists() {
                add(&format!("{dir}/{name}.md"), String::new())
            }
        }
    }
    if start.fresh && !written {
        add(&roles.tasks, note(w.tasks, &[]));
        add(&guide(language), note(w.guide, &[]));
        start.folders = [
            &roles.projects,
            &roles.knowledge,
            &roles.people,
            &roles.daily,
            &roles.inbox,
            &roles.templates,
            &roles.archive,
        ]
        .map(String::clone)
        .into()
    }
    start.roles = roles;
    Ok(start)
}

// Only what differs from what Zehin expects anyway.
fn changed(roles: &Roles) -> Map<String, Value> {
    let (ours, usual) = (json!(roles), json!(Roles::default()));
    let Value::Object(ours) = ours else {
        return Map::new();
    };
    let own = ours.into_iter().filter(|(k, v)| usual[k] != *v);
    own.collect()
}

/// Nothing that is there is written over.
pub fn make(root: &Path, start: &Start) -> io::Result<()> {
    if !root.is_dir() {
        fs::create_dir(root)?
    }
    for folder in &start.folders {
        fs::create_dir_all(root.join(folder))?
    }
    for (path, text) in &start.files {
        let path = root.join(path);
        if path.ends_with(".zehin/memory.json") {
            private(&root.join(".zehin"))?;
            write_atomic(&path, text.as_bytes())?;
            continue;
        }
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?
        }
        match fs::File::create_new(&path) {
            Ok(mut file) => {
                file.write_all(text.as_bytes())?;
                file.sync_all()?
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e),
        }
    }
    Ok(())
}
