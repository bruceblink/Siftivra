//! Synthetic tests for the opt-in seismic overlay. All coordinates and IDs are invented.
use siftivra_core::event_clues::Rules;
use siftivra_core::event_groups::seismic::{Agency, Origin, merge, replay};
use siftivra_core::event_groups::{Error, Group, Grouping, Observation, PassageId, SplitEdit};
use siftivra_core::local_filter::Report;
use siftivra_core::vnext::CanonicalArticleUrl;
use std::collections::{BTreeMap, BTreeSet};
use time::{Duration, OffsetDateTime};

fn passage(source: u32) -> PassageId {
    PassageId {
        source,
        url: CanonicalArticleUrl::parse(&format!("https://example.test/quake/{source}")).unwrap(),
        version: 1,
        start: 0,
        end: 20,
    }
}

fn origin(source: u32, agency: Agency, id: &str, seconds: i64, lat: f64, lon: f64) -> Origin {
    Origin {
        passage: passage(source),
        agency,
        event_id: id.into(),
        occurred: OffsetDateTime::UNIX_EPOCH + Duration::seconds(seconds),
        latitude_deg: lat,
        longitude_deg: lon,
    }
}

fn grouping(groups: &[&[u32]]) -> Grouping {
    Grouping {
        as_of_ms: 100,
        groups: groups
            .iter()
            .map(|members| Group {
                members: members.iter().map(|&n| passage(n)).collect(),
            })
            .collect(),
        first_seen: groups
            .iter()
            .flat_map(|members| members.iter().map(|&n| (passage(n), 10)))
            .collect::<BTreeMap<_, _>>(),
    }
}

fn memberships(grouping: &Grouping) -> BTreeSet<BTreeSet<PassageId>> {
    grouping
        .groups
        .iter()
        .map(|g| g.members.iter().cloned().collect())
        .collect()
}

fn assert_groups(actual: &Grouping, groups: &[&[u32]]) {
    assert_eq!(memberships(actual), memberships(&grouping(groups)));
    let count: usize = actual.groups.iter().map(|g| g.members.len()).sum();
    assert_eq!(count, actual.first_seen.len());
}

#[test]
fn unique_cross_agency_match_preserves_existing_language_group_and_origins() {
    let input = grouping(&[&[1, 2], &[3], &[4]]);
    let origins = vec![
        origin(1, Agency::EarthquakesCanada, "ca-one", 100, 0.0, 0.0),
        origin(2, Agency::EarthquakesCanada, "ca-one", 100, 0.0, 0.0),
        origin(3, Agency::Usgs, "us-one", 102, 0.02, 0.01),
        origin(4, Agency::EarthquakesCanada, "ca-far", 100, 0.2, 0.0),
    ];
    let result = merge(input.clone(), &origins, &[]).unwrap();
    assert_groups(&result, &[&[1, 2, 3], &[4]]);
    assert_eq!(result.first_seen, input.first_seen);
    assert_eq!(result.as_of_ms, input.as_of_ms);
    let mut reversed = origins.clone();
    reversed.reverse();
    assert_eq!(merge(input, &reversed, &[]).unwrap(), result);
}

#[test]
fn ambiguity_and_distance_or_time_mismatch_keep_events_separate() {
    let input = grouping(&[&[1], &[2], &[3], &[4], &[5]]);
    let origins = vec![
        origin(1, Agency::EarthquakesCanada, "ca-one", 100, 0.0, 0.0),
        origin(2, Agency::EarthquakesCanada, "ca-two", 102, 0.01, 0.0),
        origin(3, Agency::Usgs, "us-one", 101, 0.005, 0.0),
        origin(4, Agency::Usgs, "us-far", 101, 0.2, 0.0),
        origin(5, Agency::Usgs, "us-late", 110, 0.0, 0.0),
    ];
    let result = merge(input, &origins, &[]).unwrap();
    assert_groups(&result, &[&[1], &[2], &[3], &[4], &[5]]);
}

#[test]
fn issuer_scoped_ids_do_not_join_unrelated_events_or_same_agency() {
    let input = grouping(&[&[1], &[2], &[3]]);
    let origins = vec![
        origin(1, Agency::EarthquakesCanada, "shared", 100, 0.0, 0.0),
        origin(2, Agency::EarthquakesCanada, "other", 100, 0.0, 0.0),
        origin(3, Agency::Usgs, "shared", 120, 0.0, 0.0),
    ];
    assert_groups(&merge(input, &origins, &[]).unwrap(), &[&[1], &[2], &[3]]);
}

#[test]
fn conflicting_observations_for_one_issuer_id_disable_overlay() {
    let input = grouping(&[&[1, 2], &[3], &[4]]);
    let origins = vec![
        origin(1, Agency::EarthquakesCanada, "ca-one", 100, 0.0, 0.0),
        origin(2, Agency::EarthquakesCanada, "ca-one", 120, 0.0, 0.0),
        origin(3, Agency::Usgs, "us-one", 101, 0.0, 0.0),
        origin(4, Agency::EarthquakesCanada, "ca-two", 300, 1.0, 1.0),
    ];
    let result = merge(input.clone(), &origins, &[]).unwrap();
    assert_eq!(result, input);
}

#[test]
fn revisions_of_one_url_do_not_create_a_new_cross_agency_group() {
    let mut input = grouping(&[&[1], &[2], &[3]]);
    let mut revision = passage(1);
    revision.version = 2;
    input.groups[1].members = vec![revision.clone()];
    input.first_seen.remove(&passage(2));
    input.first_seen.insert(revision.clone(), 20);
    let mut revised_origin = origin(2, Agency::EarthquakesCanada, "ca-one", 100, 0.0, 0.0);
    revised_origin.passage = revision;
    let origins = [
        origin(1, Agency::EarthquakesCanada, "ca-one", 100, 0.0, 0.0),
        revised_origin,
        origin(3, Agency::Usgs, "us-one", 101, 0.0, 0.0),
    ];
    assert_eq!(merge(input.clone(), &origins, &[]).unwrap(), input);
}

#[test]
fn split_cannot_remove_an_ambiguous_alternative() {
    let input = grouping(&[&[1], &[2], &[3]]);
    let origins = [
        origin(1, Agency::EarthquakesCanada, "ca-one", 100, 0.0, 0.0),
        origin(2, Agency::EarthquakesCanada, "ca-two", 101, 0.01, 0.0),
        origin(3, Agency::Usgs, "us-one", 100, 0.005, 0.0),
    ];
    let split = SplitEdit {
        left: passage(2),
        right: passage(3),
        effective_ms: 90,
        separated: true,
    };
    assert_eq!(merge(input.clone(), &origins, &[split]).unwrap(), input);
}

#[test]
fn active_split_prevents_overlay_and_future_split_does_not() {
    let input = grouping(&[&[1], &[2]]);
    let origins = vec![
        origin(1, Agency::EarthquakesCanada, "ca-one", 100, 0.0, 0.0),
        origin(2, Agency::Usgs, "us-one", 102, 0.0, 0.01),
    ];
    let split = SplitEdit {
        left: passage(1),
        right: passage(2),
        effective_ms: 90,
        separated: true,
    };
    assert_groups(
        &merge(input.clone(), &origins, std::slice::from_ref(&split)).unwrap(),
        &[&[1], &[2]],
    );
    let future = SplitEdit {
        effective_ms: 101,
        ..split
    };
    assert_groups(&merge(input, &origins, &[future]).unwrap(), &[&[1, 2]]);
}

#[test]
fn time_and_distance_gates_both_apply() {
    let input = grouping(&[&[1], &[2]]);
    let canada = origin(1, Agency::EarthquakesCanada, "ca-one", 100, 0.0, 0.0);
    let inside = origin(2, Agency::Usgs, "us-one", 103, 0.08, 0.0);
    assert_groups(
        &merge(input.clone(), &[canada.clone(), inside.clone()], &[]).unwrap(),
        &[&[1, 2]],
    );
    for outside in [
        origin(2, Agency::Usgs, "us-one", 104, 0.08, 0.0),
        origin(2, Agency::Usgs, "us-one", 103, 0.10, 0.0),
    ] {
        assert_groups(
            &merge(input.clone(), &[canada.clone(), outside], &[]).unwrap(),
            &[&[1], &[2]],
        );
    }
}

#[test]
fn invalid_coordinates_and_invalid_partition_are_rejected() {
    let input = grouping(&[&[1], &[2]]);
    let canada = origin(1, Agency::EarthquakesCanada, "ca-one", 100, 0.0, 0.0);
    for (lat, lon) in [
        (f64::NAN, 0.0),
        (91.0, 0.0),
        (0.0, 181.0),
        (0.0, f64::INFINITY),
    ] {
        let invalid = origin(2, Agency::Usgs, "us-one", 101, lat, lon);
        assert_eq!(
            merge(input.clone(), &[canada.clone(), invalid], &[]),
            Err(Error::Invalid)
        );
    }
    let mut invalid = input;
    invalid.groups[1].members.push(passage(1));
    assert_eq!(merge(invalid, &[canada], &[]), Err(Error::Invalid));
}

#[test]
fn existing_group_cannot_be_partially_absorbed() {
    let input = grouping(&[&[1, 4], &[2], &[3]]);
    let origins = [
        origin(1, Agency::EarthquakesCanada, "ca-one", 100, 0.0, 0.0),
        origin(2, Agency::Usgs, "us-one", 101, 0.0, 0.0),
        origin(3, Agency::EarthquakesCanada, "ca-two", 200, 1.0, 1.0),
    ];
    assert_eq!(merge(input.clone(), &origins, &[]).unwrap(), input);
}

fn bulletin(source: u32, url: &str, body: &str, seen: u64) -> Observation {
    Observation {
        report: Report {
            source,
            url: CanonicalArticleUrl::parse(url).unwrap(),
            version: 1,
            event_day: None,
            complete: true,
            title: "Synthetic bulletin".into(),
            body: body.into(),
        },
        first_seen_ms: seen,
    }
}

fn whole_passage(observation: &Observation) -> PassageId {
    let report = &observation.report;
    PassageId {
        source: report.source,
        url: report.url.clone(),
        version: report.version,
        start: 0,
        end: report.body.len(),
    }
}

#[test]
fn replay_respects_cutoffs_and_split_undo_for_synthetic_bulletins() {
    let canada = bulletin(
        1,
        "https://earthquakescanada.nrcan.gc.ca/recent/2031/20310401.0203/index-en.php",
        "Local date: 2031-03-31 | Latitude: 42.5 North | Longitude: 120.25 West | UT date and time: 2031-04-01 02:03:04 UT",
        10,
    );
    let usgs = bulletin(
        2,
        "https://earthquake.usgs.gov/earthquakes/eventpage/usABC123",
        "updated: 2031-04-03T05:06:07Z; time: 2031-04-01T02:03:06Z; latitude: 42.51; longitude: -120.25; type: earthquake; net: us; locationSource: us; magSource: us; id: usABC123; status: reviewed",
        20,
    );
    let ids = [whole_passage(&canada), whole_passage(&usgs)];
    let rules = Rules {
        literals: vec![],
        time_cues: vec![],
        notices: vec![],
    };
    let edits = [
        SplitEdit {
            left: ids[0].clone(),
            right: ids[1].clone(),
            effective_ms: 30,
            separated: true,
        },
        SplitEdit {
            left: ids[1].clone(),
            right: ids[0].clone(),
            effective_ms: 40,
            separated: false,
        },
    ];
    let observations = [canada, usgs];
    let early = replay(&observations, &rules, &edits, 15).unwrap();
    assert_eq!(
        memberships(&early),
        [BTreeSet::from([ids[0].clone()])].into()
    );
    let joined = replay(&observations, &rules, &edits, 25).unwrap();
    assert_eq!(memberships(&joined), [ids.iter().cloned().collect()].into());
    let split = replay(&observations, &rules, &edits, 35).unwrap();
    let separate = ids.iter().cloned().map(|id| BTreeSet::from([id])).collect();
    assert_eq!(memberships(&split), separate);
    let restored = replay(&observations, &rules, &edits, 45).unwrap();
    assert_eq!(memberships(&restored), memberships(&joined));
}
