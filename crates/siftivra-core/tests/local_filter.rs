use siftivra_core::local_filter::*;
use siftivra_core::vnext::CanonicalArticleUrl;

fn report(n: u32, day: Option<u32>, text: &str) -> Report {
    Report {
        url: CanonicalArticleUrl::parse(&format!("https://example.test/{n}")).unwrap(),
        version: 1,
        source: n,
        event_day: day,
        complete: true,
        title: "甲公司宣布裁员计划".into(),
        body: text.into(),
    }
}

#[test]
fn zero_feedback_keeps_every_source_and_differing_text() {
    let original = "甲公司三月宣布裁员1000人，实际执行情况未知。";
    let mut input: Vec<_> = (1..=101).map(|n| report(n, Some(90), original)).collect();
    for (n, day, text) in [
        (
            102,
            90,
            "甲公司三月宣布裁员1000人，实际执行情况未知。工会反驳该说法。",
        ),
        (103, 90, "甲公司三月宣布裁员800人，实际执行情况未知。"),
        (104, 90, "甲公司三月未宣布裁员1000人，实际执行情况未知。"),
        (105, 270, original),
        (106, 270, "甲公司三月宣布裁员1000人，九月宣布另一轮裁员。"),
    ] {
        input.push(report(n, Some(day), text));
    }
    let result = filter(input.clone()).unwrap();
    assert_eq!(result.groups.len(), 6);
    assert_eq!(result.groups[0].reports.len(), 101);
    assert_eq!(result.groups[0].reports[100].source, 101);
    assert!(result.related.iter().any(|link| link.from != link.to));
    input.reverse();
    assert_eq!(result, filter(input).unwrap());
}

#[test]
fn partial_or_undated_material_is_not_folded() {
    let mut a = report(1, Some(1), "相同文字");
    a.complete = false;
    let mut b = a.clone();
    b.source = 2;
    b.url = report(2, None, "").url;
    let result = filter(vec![
        a,
        b,
        report(3, None, "相同文字"),
        report(4, None, "相同文字"),
    ])
    .unwrap();
    assert_eq!(result.groups.len(), 4);
}

#[test]
fn identical_body_different_headline_remains_visible() {
    let first = report(1, Some(1), "相同正文");
    let other = Report {
        title: "工会质疑甲公司的说法".into(),
        ..report(2, Some(1), "相同正文")
    };
    assert_eq!(filter(vec![first, other]).unwrap().groups.len(), 2);
}

#[test]
fn malformed_or_conflicting_inputs_fail_as_a_whole() {
    let a = report(1, Some(1), "消息");
    assert_eq!(filter(vec![a.clone(), a.clone()]).unwrap().groups.len(), 1);
    let b = Report {
        body: "反证".into(),
        ..a.clone()
    };
    assert_eq!(filter(vec![a, b]).unwrap_err(), Error::Conflict);
    assert_eq!(
        filter(vec![report(1, Some(1), &"字".repeat(MAX_TEXT_BYTES))]).unwrap_err(),
        Error::Invalid
    );
    assert_eq!(
        filter(vec![report(1, Some(1), "消息"); MAX_REPORTS + 1]).unwrap_err(),
        Error::TooMany
    );
}

#[test]
fn related_candidates_are_local_ranked_and_bounded_never_folded() {
    let first = report(1, Some(1), "甲公司裁员计划涉及1000人");
    let variant = report(2, Some(1), "甲公司裁员计划涉及800人");
    let mut input = vec![first, variant];
    for n in 3..20 {
        input.push(Report {
            title: "其他".into(),
            ..report(n, Some(n), "气象预报今日降雨")
        });
    }
    let result = filter(input).unwrap();
    assert_eq!(result.groups.len(), 19);
    assert!(result.related.iter().filter(|l| l.from == 0).count() <= MAX_RELATED);
    assert_eq!(result.related.iter().find(|l| l.from == 0).unwrap().to, 1);
}

#[test]
fn lexical_budget_is_explicit_and_does_not_hide_reports() {
    let body: String = (0x4e00..0x4f00)
        .map(|n| char::from_u32(n).unwrap())
        .collect();
    let input = (1..=20).map(|n| report(n, Some(n), &body)).collect();
    let result = filter(input).unwrap();
    assert_eq!(result.groups.len(), 20);
    assert_eq!(result.truncated_queries.len(), 20);
    assert_eq!(result.truncated_results.len(), 20);
    assert_eq!(result.related.len(), 20 * MAX_RELATED);
}

#[test]
fn unique_terms_do_not_use_cross_report_query_budget() {
    let rare: String = (0x4e00..0x4f00)
        .map(|n| char::from_u32(n).unwrap())
        .collect();
    let a = Report {
        title: "独特标题".into(),
        ..report(1, Some(1), &format!("{rare} 光伏储能增长"))
    };
    let b = Report {
        title: "新能源".into(),
        ..report(2, Some(1), "光伏储能增长")
    };
    let c = Report {
        title: "其他行业".into(),
        ..report(3, Some(1), "光伏设备采购计划")
    };
    let result = filter(vec![a, b, c]).unwrap();
    assert_eq!(result.related.iter().find(|l| l.from == 0).unwrap().to, 1);
    assert!(!result.truncated_queries.contains(&0));
}

#[test]
fn roundup_passages_find_separate_sources_without_crossing_sections() {
    let a = report(1, Some(90), "三月裁员");
    let b = report(2, Some(270), "九月招聘");
    let mut roundup = report(3, None, "　📌三月裁员  \r\n\r\n九月招聘\n");
    roundup.version = 7;
    let input = vec![roundup, b, a];
    let index = filter_passages(input.clone()).unwrap();
    assert_eq!(index.groups.len(), 3);
    assert_eq!(index.passages.len(), 4);
    let links: Vec<_> = index.related.iter().map(|r| (r.from, r.to)).collect();
    assert_eq!(links, [(0, 2), (1, 3), (2, 0), (3, 1)]);
    for (p, expected) in index.passages[2..].iter().zip(["📌三月裁员", "九月招聘"]) {
        let source = &index.groups[p.group].reports[0];
        assert_eq!(source.version, 7);
        assert_eq!(&source.body[p.bytes.clone()], expected);
    }
    assert_eq!(
        index,
        filter_passages(input.into_iter().rev().collect()).unwrap()
    );
}

#[test]
fn copies_keep_byte_anchors_and_candidates_cannot_crowd_out_other_groups() {
    let text = "供水覆盖率\n".repeat(12);
    let mut input: Vec<_> = (1..=101).map(|n| report(n, Some(5), &text)).collect();
    input.push(report(102, None, "供水覆盖率修订"));
    input.push(report(103, None, "供水覆盖率下降"));
    let index = filter_passages(input).unwrap();
    assert_eq!(index.groups[0].reports.len(), 101);
    assert_eq!(index.passages.len(), 14);
    let last = &index.passages[11];
    for copy in &index.groups[last.group].reports {
        assert_eq!(&copy.body[last.bytes.clone()], "供水覆盖率");
    }
    assert_eq!(index.related.iter().filter(|l| l.from == 12).count(), 2);
    assert!(index.truncated_results.is_empty());
    assert!(
        index
            .related
            .iter()
            .all(|l| index.passages[l.from].group != index.passages[l.to].group)
    );
}

#[test]
fn passage_retrieval_does_not_match_headlines_or_join_lines() {
    let index =
        filter_passages(vec![report(1, None, "光伏\n储能"), report(2, None, "伏储")]).unwrap();
    assert!(index.related.is_empty());
    assert_eq!(index.passages.len(), 3);
}

#[test]
fn passage_limit_is_explicit_and_does_not_change_report_filter() {
    let full = "字\n".repeat(MAX_PASSAGES);
    let a = report(1, None, &full);
    assert_eq!(
        filter_passages(vec![a.clone()]).unwrap().passages.len(),
        MAX_PASSAGES
    );
    let input = vec![a, report(2, None, "另段")];
    assert_eq!(filter_passages(input.clone()).unwrap_err(), Error::TooMany);
    assert_eq!(filter(input).unwrap().groups.len(), 2);
}

#[test]
fn passage_limits_count_only_cross_group_terms_and_distinct_destinations() {
    let unique: String = (0x4e00..0x4f00)
        .map(|n| char::from_u32(n).unwrap())
        .collect();
    let a = report(1, None, &format!("{unique} 公告\n{unique}"));
    let mut input = vec![a];
    input.extend((2..12).map(|n| report(n, None, "公告")));
    let index = filter_passages(input).unwrap();
    assert!(index.truncated_queries.is_empty());
    assert!(index.truncated_results.contains(&0));
    assert_eq!(
        index.related.iter().filter(|l| l.from == 0).count(),
        MAX_RELATED
    );
}
