//! Works out the slow parts of a scenario and stores them in the site bundle.

use hd_sim::Scenario;
use hd_sim::physics::World;
use hd_sim::sim::{Prepared, blaze, flood, write_state};
use hd_sim::site::{Fault, Site, collapse};
use rayon::prelude::*;
use std::path::Path;
use std::time::Instant;

/// Every `site/scenario` found under a folder of bundles.
pub fn scenarios(sites: &Path) -> Result<Vec<String>, Fault> {
    let mut out = Vec::new();
    for site in std::fs::read_dir(sites).map_err(|e| format!("{}: {e}", sites.display()))? {
        let site = site?.path();
        if !site.is_dir() {
            continue;
        }
        for file in std::fs::read_dir(&site)? {
            let file = file?.path();
            let (Some(stem), Some(folder)) = (file.file_stem().and_then(|s| s.to_str()), site.file_name().and_then(|s| s.to_str())) else { continue };
            if file.extension().is_some_and(|e| e == "json") && stem != "site" {
                out.push(format!("{folder}/{stem}"));
            }
        }
    }
    out.sort();
    Ok(out)
}

pub fn prepare(sites: &Path, name: &str) -> Result<(), Fault> {
    let clock = Instant::now();
    let s = Scenario::read(sites, name)?;
    let root = sites.join(&s.site);
    // Start from nothing, so that stale results cannot slip in.
    let folder = Prepared::ruins(&root, &s.id);
    for old in [Prepared::water(&root, &s), Prepared::smoke(&root, &s.id)] {
        if old.exists() && !old.ends_with("calm.water") {
            std::fs::remove_file(old)?;
        }
    }
    if !s.falls.is_empty() {
        std::fs::create_dir_all(&folder)?;
        let spec: hd_sim::site::Spec = hd_sim::site::read_json(&root.join("site.json"))?;
        s.falls.par_iter().try_for_each(|(id, fall)| -> Result<(), Fault> {
            let mut b = spec.buildings.iter().find(|b| b.id == *id).cloned().ok_or_else(|| format!("{name}: no building {id}"))?;
            b.open = true;
            let parts = fall.prepare(hd_sim::site::build(&b));
            std::fs::write(folder.join(format!("{id}.pose")), collapse::encode(&fall.run(&parts)))?;
            Ok(())
        })?;
    }
    let site = Site::load(&root, s.ground.as_deref(), &s.falls, Some(&folder))?;
    if site.spec.river.is_some() {
        let water = flood(&site, s.flood.as_ref(), &s, &root);
        write_state(&Prepared::water(&root, &s), &water.save())?;
    }
    if let Some(b) = &s.blaze {
        let mut world = World::new();
        site.install(&mut world, false);
        let (smoke, _) = blaze(&site, &world, b, s.weather.celsius, None)?;
        write_state(&Prepared::smoke(&root, &s.id), &smoke.state())?;
    }
    println!("{name}: prepared in {:.1} s", clock.elapsed().as_secs_f64());
    Ok(())
}
