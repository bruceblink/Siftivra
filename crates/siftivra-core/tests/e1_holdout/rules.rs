//! Frozen vocabulary for all stories and cutoffs. No fixture text or labels enter here.
//! Broad statistical fields, actions and regions are deliberately shared across languages.
use siftivra_core::event_clues::{Kind, Literal, NoticeRule, Rules, TimeCue, TimeRole};

type Aliases = (Kind, u32, &'static [&'static str]);

const ALIASES: &[Aliases] = &[
    (Kind::Subject, 1, &["employment", "emploi", "Beschäftigung"]),
    (
        Kind::Subject,
        2,
        &["unemployment", "chômage", "Arbeitslosigkeit"],
    ),
    (
        Kind::Subject,
        3,
        &[
            "consumer prices",
            "prix à la consommation",
            "Verbraucherpreise",
        ],
    ),
    (
        Kind::Subject,
        4,
        &[
            "gross domestic product",
            "produit intérieur brut",
            "Bruttoinlandsprodukt",
            "GDP",
            "PIB",
            "BIP",
        ],
    ),
    (Kind::Subject, 5, &["population", "Bevölkerung"]),
    (Kind::Subject, 6, &["trade", "commerce", "Handel"]),
    (Kind::Subject, 7, &["inflation", "Inflation"]),
    (Kind::Subject, 8, &["production", "Produktion"]),
    (
        Kind::Action,
        20,
        &[
            "increased",
            "rose",
            "increases",
            "augmenté",
            "hausse",
            "gestiegen",
            "stieg",
        ],
    ),
    (
        Kind::Action,
        21,
        &[
            "decreased",
            "fell",
            "decreases",
            "diminué",
            "baisse",
            "gesunken",
            "sank",
        ],
    ),
    (
        Kind::Action,
        22,
        &[
            "revised",
            "revision",
            "révisé",
            "révision",
            "revidiert",
            "Revision",
        ],
    ),
    (
        Kind::Action,
        23,
        &[
            "released",
            "published",
            "publié",
            "publication",
            "veröffentlicht",
        ],
    ),
    (Kind::Region, 40, &["Canada", "Kanada"]),
    (
        Kind::Region,
        41,
        &[
            "European Union",
            "Union européenne",
            "Europäische Union",
            "EU",
        ],
    ),
    (Kind::Region, 42, &["euro area", "zone euro", "Euroraum"]),
    (Kind::Region, 43, &["Germany", "Allemagne", "Deutschland"]),
    (Kind::Region, 44, &["France", "Frankreich"]),
    (
        Kind::Region,
        45,
        &["United States", "États-Unis", "Vereinigte Staaten"],
    ),
];

pub fn frozen() -> Rules {
    let literals = ALIASES
        .iter()
        .flat_map(|&(kind, id, aliases)| {
            aliases.iter().map(move |&text| Literal {
                kind,
                id,
                text: text.into(),
            })
        })
        .collect();
    let time_cues = [
        (TimeRole::Occurrence, "occurred"),
        (TimeRole::Occurrence, "occurred on"),
        (TimeRole::Occurrence, "survenu le"),
        (TimeRole::Occurrence, "ereignete sich am"),
        (TimeRole::Publication, "published"),
        (TimeRole::Publication, "publié le"),
        (TimeRole::Publication, "veröffentlicht am"),
        (TimeRole::Revision, "revised"),
        (TimeRole::Revision, "révisé le"),
        (TimeRole::Revision, "revidiert am"),
        (TimeRole::StatisticalPeriod, "reference period"),
        (TimeRole::StatisticalPeriod, "période de référence"),
        (TimeRole::StatisticalPeriod, "Berichtszeitraum"),
    ]
    .into_iter()
    .map(|(role, text)| TimeCue {
        role,
        text: text.into(),
    })
    .collect();
    // Generic formats already exercised by the production API's synthetic tests.
    let notices = [("H", 1), ("E", 1), ("W", 1), ("USDL", 2)]
        .into_iter()
        .map(|(prefix, numeric_parts)| NoticeRule {
            prefix: prefix.into(),
            numeric_parts,
        })
        .collect();
    Rules {
        literals,
        time_cues,
        notices,
    }
}

/// Separate generic seismic vocabulary. Regions remain distinct in scope.
/// The field spellings below are taken from the two bulletin formats or their
/// conventional UTC equivalents. No event identifiers or measured values enter.
pub fn seismic() -> Rules {
    let literals = [
        (
            Kind::Subject,
            60,
            &["Earthquake", "earthquake", "Séisme", "séisme"][..],
        ),
        (
            Kind::Action,
            61,
            &["Earthquake", "earthquake", "Séisme", "séisme"][..],
        ),
        (Kind::Region, 40, &["Canada"][..]),
        (
            Kind::Region,
            62,
            &["British Columbia", "Colombie-Britannique"][..],
        ),
    ]
    .into_iter()
    .flat_map(|(kind, id, aliases)| {
        aliases.iter().map(move |&text| Literal {
            kind,
            id,
            text: text.into(),
        })
    })
    .collect();
    let time_cues = [
        (TimeRole::Occurrence, "time:"),
        (TimeRole::Occurrence, "UT Date and Time"),
        (TimeRole::Occurrence, "UT date and time"),
        (TimeRole::Occurrence, "UTC Date and Time"),
        (TimeRole::Occurrence, "UTC Date/Time"),
        (TimeRole::Occurrence, "Date et heure TU"),
        (TimeRole::Occurrence, "Date et heure UTC"),
        (TimeRole::Occurrence, "date et heure TU"),
        (TimeRole::Occurrence, "date et heure UTC"),
        (TimeRole::Occurrence, "occurred"),
        (TimeRole::Occurrence, "occurred on"),
        (TimeRole::Occurrence, "survenu le"),
        (TimeRole::Occurrence, "ereignete sich am"),
        (TimeRole::Publication, "published"),
        (TimeRole::Publication, "publié le"),
        (TimeRole::Revision, "updated:"),
        (TimeRole::Revision, "revised"),
        (TimeRole::Revision, "révisé le"),
    ]
    .into_iter()
    .map(|(role, text)| TimeCue {
        role,
        text: text.into(),
    })
    .collect();
    Rules {
        literals,
        time_cues,
        notices: vec![NoticeRule::compact("us"), NoticeRule::compact("uw")],
    }
}
