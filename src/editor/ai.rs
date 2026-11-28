use klm::family::{FamilyMember, FamilyRole, MemberId};
use klm::storage::KpackRecipe;
use klm::{Kognitara, PULSAR_PRIMES, current_timestamp};
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;

pub struct AiRequest {
    pub command: String,
    pub file_name: Option<String>,
    pub context_code: Option<String>,
}

pub struct AiResponse {
    pub title: String,
    pub content: String,
    pub status_hint: String,
}

pub struct AiTask {
    pub receiver: Receiver<Result<AiResponse, String>>,
}

pub fn start(request: AiRequest) -> Result<AiTask, String> {
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new()
        .name("qwx-kognitara".to_string())
        .spawn(move || {
            let result = execute_kognitara(request);
            let _ = sender.send(result);
        })
        .map_err(|e| format!("Impossible de lancer Kōgnitara : {e}"))?;
    Ok(AiTask { receiver })
}

fn storage_root() -> PathBuf {
    env::var_os("KOGNITARA_PATH")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/mnt/kognitara"))
}

fn load_latest(data_path: &Path) -> Result<Kognitara, String> {
    if !data_path.exists() {
        return Ok(Kognitara::new(
            env::var("KOGNITARA_SANCTUARY_NAME")
                .unwrap_or_else(|_| "Sanctuary of House Ki".to_string()),
        ));
    }
    let file = File::open(data_path).map_err(|e| format!("Registre illisible : {e}"))?;
    let reader = BufReader::new(file);
    let mut last_recipe: Option<KpackRecipe> = None;

    for line in reader.lines().map_while(Result::ok) {
        if let Ok(recipe) = serde_json::from_str::<KpackRecipe>(&line) {
            last_recipe = Some(recipe);
        }
    }

    let recipe = last_recipe.ok_or("Aucun snapshot valide dans le registre KLM")?;
    let json_bytes = recipe
        .decode()
        .map_err(|e| format!("Échec décompression Kpack : {e}"))?;
    serde_json::from_slice(&json_bytes).map_err(|e| format!("Snapshot corrompu : {e}"))
}

fn save_snapshot(kognitara: &Kognitara, data_path: &Path) -> Result<(), String> {
    if let Some(parent) = data_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Création dossier impossible : {e}"))?;
    }
    let json = serde_json::to_vec(kognitara).map_err(|e| format!("Sérialisation JSON : {e}"))?;
    let recipe = KpackRecipe::encode(&json);
    let mut record =
        serde_json::to_vec(&recipe).map_err(|e| format!("Sérialisation Kpack : {e}"))?;
    record.push(b'\n');

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(data_path)
        .map_err(|e| format!("Ouverture registre impossible : {e}"))?;
    file.write_all(&record)
        .map_err(|e| format!("Écriture registre impossible : {e}"))?;
    file.sync_all()
        .map_err(|e| format!("Sync disque impossible : {e}"))?;
    Ok(())
}

fn execute_kognitara(req: AiRequest) -> Result<AiResponse, String> {
    let root = storage_root();
    fs::create_dir_all(&root).map_err(|e| format!("Dossier Kōgnitara inaccessible : {e}"))?;

    // Verrou partagé avec klm / klm-research.service
    let lock_file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join("registry.lock"))
        .map_err(|e| format!("Verrou KLM impossible : {e}"))?;
    lock_file
        .lock()
        .map_err(|e| format!("Mémoire KLM occupée : {e}"))?;

    let data_path = root.join("data");
    let mut mind = load_latest(&data_path)?;

    let user_name = env::var("USER").unwrap_or_else(|_| "founder".to_string());
    let member_id = MemberId::from(user_name.clone());
    if !mind.sanctuary.is_family(&member_id) {
        mind.sanctuary.register_member(FamilyMember::new(
            user_name.clone(),
            user_name,
            FamilyRole::Parent,
        ));
    }

    let raw = req.command.trim();
    let mut dirty = false;

    let (title, body) = if raw.eq_ignore_ascii_case("status") {
        let mut out = format!(
            "# État de Kōgnitara\n\n- **Cosmos** : {}\n- **Époque** : {}\n- **Stade** : {:?}\n\n## Cube de Hamon (8 cerveaux)\n",
            mind.swarm.cosmic_clock.status_summary(),
            mind.swarm.global_epoch,
            mind.developmental_stage()
        );
        for (coord, brain) in &mind.swarm.brains {
            out.push_str(&format!(
                "- `#{:03b}` [P={}] {:?} | Phase: {:?} | Tension: {:.2} | Concepts: {}\n",
                coord.0,
                PULSAR_PRIMES[coord.0 as usize],
                brain.specialization,
                brain.phase,
                brain.state.cognitive_tension,
                brain.tree.concepts.len()
            ));
        }
        ("Kōgnitara · Status".to_string(), out)
    } else if raw.eq_ignore_ascii_case("nap") || raw.eq_ignore_ascii_case("sieste") {
        let logs = mind.nap_cycle();
        dirty = true;
        (
            "Kōgnitara · Micro-Décantation".to_string(),
            format!("# Micro-décantation hébbienne\n\n{}", logs.join("\n")),
        )
    } else if let Some(concept) = raw.strip_prefix("man ") {
        let concept = concept.trim();
        let page = mind
            .render_markdown_page(concept)
            .ok_or_else(|| format!("Concept '{concept}' introuvable dans l'Arbre."))?;
        (format!("Kōgnitara · Man: {concept}"), page)
    } else if let Some(rest) = raw.strip_prefix("teach ") {
        let (label, desc) = rest
            .split_once('|')
            .ok_or("Usage : @ai teach <concept> | <explication>")?;
        let label = label.trim();
        let desc = desc.trim();
        mind.teach_concept(&member_id, &label.to_lowercase(), label, desc, &["qwx"])
            .map_err(|e| e.to_string())?;
        dirty = true;
        (
            format!("Kōgnitara · Enseignement: {label}"),
            format!("# Concept gravé : {label}\n\n{desc}"),
        )
    } else if let Some(topic) = raw.strip_prefix("council") {
        let subject = if topic.trim().is_empty() {
            req.file_name
                .clone()
                .unwrap_or_else(|| "Sagesse du Sanctuaire".to_string())
        } else {
            topic.trim().to_string()
        };
        let delib = mind.convene_council(&subject).map_err(|e| e.to_string())?;
        dirty = true;
        let mut out = format!(
            "# Conseil des Anciens · {subject}\n\n- **Verdict** : {:?} (Harmonie : {:.2})\n- **Guidance** : {}\n\n",
            delib.verdict, delib.consensus_harmony, delib.collective_socratic_guidance
        );
        for c in delib.counsels {
            out.push_str(&format!(
                "### {} ({:?})\n> {}\n\n",
                c.elder_name, c.archetype, c.socratic_question
            ));
        }
        ("Kōgnitara · Conseil".to_string(), out)
    } else {
        // Dialogue standard avec contexte optionnel du fichier/sélection
        let prompt = match (&req.file_name, &req.context_code) {
            (Some(name), Some(code)) if !code.trim().is_empty() => {
                format!("{raw}\n\n[Contexte {name}]\n{code}")
            }
            _ => raw.to_string(),
        };
        let (response, _) = mind.converse(&member_id, &prompt);
        mind.swarm.cosmic_clock.last_human_timestamp = current_timestamp();
        dirty = true;
        (
            "Kōgnitara".to_string(),
            format!("# Demande\n> {raw}\n\n# Réponse\n{response}"),
        )
    };

    if dirty {
        save_snapshot(&mind, &data_path)?;
    }

    Ok(AiResponse {
        title,
        content: body,
        status_hint: "Kōgnitara · Facet Back".to_string(),
    })
}
