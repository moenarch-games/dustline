//! `falls LAND SECONDS FROM TO CLAN CLAN [CLAN]`: who has how many rifles, and where, as the camps fall.
use dustline_sim::rival::{Doctrine, Mind};
use dustline_sim::sight::power;
use dustline_sim::{
    Clan, Difficulty, Event, FogOfWar, LandSize, Profession, Resource, Rival, Setup, World,
};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let set: Vec<String> = a
        .iter()
        .filter_map(|x| x.strip_prefix("set=").map(str::to_owned))
        .collect();
    let a: Vec<&String> = a.iter().filter(|x| !x.starts_with("set=")).collect();
    let land = LandSize::ALL
        .into_iter()
        .find(|l| l.name().eq_ignore_ascii_case(a[0]))
        .unwrap();
    let every: f32 = a[1].parse().unwrap();
    let (from, to): (u64, u64) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let clans: Vec<Clan> = a[4..]
        .iter()
        .map(|n| {
            Clan::ALL
                .into_iter()
                .find(|c| c.name().to_lowercase().starts_with(n.as_str()))
                .unwrap()
        })
        .collect();
    for seed in from..=to {
        dustline_sim::knob::set(&set.join(","));
        let rivals = clans[1..]
            .iter()
            .map(|c| Rival {
                clan: Some(*c),
                skill: Difficulty::Normal,
            })
            .collect();
        let setup = Setup {
            seed,
            land,
            clan: clans[0],
            rivals,
            fog: FogOfWar::Unknown,
            outposts: true,
        };
        let mut w = World::new(&setup);
        for t in &mut w.tribes {
            t.mind = Some(Mind::new(Doctrine::RAIDERS));
        }
        println!("== seed {seed}");
        let mut next = 0.0;
        while !w.is_over() && w.seconds() < 6000.0 {
            w.tick();
            let mut show = w.seconds() >= next;
            let mut what = String::new();
            for e in w.take_events() {
                if let Event::Yielded { base, of, people } = e {
                    let b = &w.bases[base.index()];
                    what += &format!(
                        " | {} takes {} of {}",
                        &w.tribes[b.tribe.index()].clan.name()[..1],
                        people,
                        &w.tribes[of.index()].clan.name()[..1]
                    );
                    show = true;
                }
            }
            if !show {
                continue;
            }
            if what.is_empty() {
                next += every;
            }
            print!("{:5.1}", w.seconds() / 60.0);
            for t in &w.tribes {
                let home = w.bases_of(t.id).next().map(|b| b.at);
                let (mut all, mut at, mut n, mut m) = (0.0, 0.0, 0, 0);
                for p in w.folk(t.id).filter(|p| p.is_soldier() && p.is_up()) {
                    all += power(p);
                    n += 1;
                    if home.is_some_and(|h| h.distance(p.spot()) < 90.0) {
                        at += power(p);
                        m += 1;
                    }
                }
                print!(
                    "  {} {:3}p {:2}c {:2}r({:2}) {:4.1}({:4.1}) sc{:3.0} w{:3.0} d{:2} k{:2}",
                    &t.clan.name()[..1],
                    w.folk(t.id).count(),
                    w.bases_of(t.id).count(),
                    n,
                    m,
                    all,
                    at,
                    w.bases_of(t.id)
                        .map(|b| b.stock[dustline_sim::Resource::Scrap])
                        .sum::<f32>(),
                    w.bases_of(t.id)
                        .map(|b| b.stock[dustline_sim::Resource::Water])
                        .sum::<f32>(),
                    t.dead,
                    t.kills
                );
            }
            println!("{what}");
            if set.iter().any(|x| x.contains("more:1")) {
                for t in &w.tribes {
                    use dustline_sim::Sex;
                    let g = |sx: Sex| w.folk(t.id).filter(|p| p.is_grown() && p.sex == sx).count();
                    let mut men = std::collections::BTreeMap::new();
                    for p in w.folk(t.id).filter(|p| p.is_grown() && p.sex == Sex::Man) {
                        *men.entry(p.training.map_or(p.profession, |x| x.to).name())
                            .or_insert(0) += 1;
                    }
                    let hurt = w
                        .folk(t.id)
                        .filter(|p| p.is_soldier() && (!p.is_up() || p.health < 65.0))
                        .count();
                    let kids = w.folk(t.id).filter(|p| !p.is_grown()).count();
                    let wa = w
                        .folk(t.id)
                        .filter(|p| p.is_soldier() && p.sex == Sex::Woman)
                        .count();
                    println!(
                        "    {} men {} women {} (armed {wa}) kids {kids} hurt {hurt} men do {men:?}",
                        &t.clan.name()[..1],
                        g(Sex::Man),
                        g(Sex::Woman)
                    );
                    let pl = w.folk(t.id).filter(|p| p.is_soldier() && p.plated).count();
                    let tr = |x: Profession| {
                        w.folk(t.id)
                            .filter(|p| p.profession == x && p.training.is_none())
                            .count()
                    };
                    let seam: f32 = w.bases_of(t.id).map(|b| b.seam).sum();
                    let near: f32 = w
                        .deposits
                        .iter()
                        .filter(|d| {
                            d.good == Resource::Scrap
                                && w.bases_of(t.id).any(|b| b.at.distance(d.at) < 60.0)
                        })
                        .map(|d| d.amount)
                        .sum();
                    let mut kinds = std::collections::BTreeMap::new();
                    for b in w.buildings.iter().filter(|b| b.tribe == t.id && !b.gone) {
                        *kinds.entry(b.kind.spec().name).or_insert(0) += 1;
                    }
                    let worth: f32 = w
                        .buildings
                        .iter()
                        .filter(|b| b.tribe == t.id)
                        .map(|b| b.kind.spec().scrap)
                        .sum();
                    let hauled: f32 = w
                        .vehicles
                        .iter()
                        .filter(|v| v.tribe == t.id)
                        .map(|v| v.delivered)
                        .sum();
                    println!(
                        "        {} plated {pl} hands {} farm {} mine {} drive {} seam {seam:.0} near {near:.0} veh {} worth {worth:.0} hauled {hauled:.0} {kinds:?}",
                        &t.clan.name()[..1],
                        tr(Profession::Hand),
                        tr(Profession::Farmer),
                        tr(Profession::Miner),
                        tr(Profession::Driver),
                        w.vehicles_of(t.id).count()
                    );
                }
            }
        }
    }
}
