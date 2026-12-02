use difftrio::Merger;
use serde_json::json;

#[test]
fn non_overlapping_states() {
    let base = json!({
        "text": "Hello world",
        "arr": json!([1, 2, 3]),
    });
    let rev1 = json!({
        "text": "Hello world",
        "arr": json!([1, 2, 3]),
        "newval_1": json!({
            "more": 24,
        }),
    });
    let rev2 = json!({
        "text": "Hello world",
        "arr": json!([1, 2, 3]),
        "newval_2": 39,
    });

    let mut merger = Merger::new(base, rev1, rev2).expect("failed to create Merger state object");
    let report = merger.merge();

    assert_eq!(report.status, true);
    assert_eq!(report.conflicts.len(), 0);
}

#[test]
fn rename_conflicts() {
    let base = json!({
        "text": "Hello world",
        "arr": json!([1, 2, 3]),
    });
    let rev1 = json!({
        "text": "Hello world",
        "arr1": json!([1, 2, 3]),
    });
    let rev2 = json!({
        "text": "Hello world",
        "arr2": json!([1, 2, 3]),
    });

    let mut merger = Merger::new(base, rev1, rev2).expect("failed to create Merger state object");
    let report = merger.merge();

    assert_eq!(report.status, true);
    assert_eq!(report.conflicts.len(), 0);
}

#[test]
fn multi_conflict_reports() {
    let base = json!({
        "text": "Hello world",
        "arr": json!([1, 2, 3]),
    });
    let rev1 = json!({
        "text": "Hello world",
        "arr": json!([1, 2, 3, 4]),
        "num": 20,
    });
    let rev2 = json!({
        "text": "Hello world",
        "arr": json!([1, 2, 3, 5]),
        "num": 30,
    });

    let mut merger = Merger::new(base, rev1, rev2).expect("failed to create Merger state object");
    let report = merger.merge();

    assert_eq!(report.status, false);
    assert!(report.conflicts.len() > 0);
}

#[test]
fn two_sided_delete() {
    let base = json!({
        "text": "Hello world",
        "arr": json!([1, 2, 3]),
    });
    let rev1 = json!({
        "text": "Hello world",
    });
    let rev2 = json!({
        "text": "Hello world",
    });

    let mut merger = Merger::new(base, rev1, rev2).expect("failed to create Merger state object");
    let report = merger.merge();

    assert_eq!(report.status, true);
    assert_eq!(report.conflicts.len(), 0);
}

#[test]
fn delete_vs_modify_conflict() {
    let base = json!({
        "text": "Hello world",
        "arr": json!([1, 2, 3]),
    });
    let rev1 = json!({
        "text": "Hello world",
    });
    let rev2 = json!({
        "text": "Hello world",
        "arr": json!([1, 2, 3, 5]),
    });

    let mut merger = Merger::new(base, rev1, rev2).expect("failed to create Merger state object");
    let report = merger.merge();

    assert_eq!(report.status, false);
    assert!(report.conflicts.len() > 0);
}

#[test]
fn delete_vs_unchanged_conflict() {
    let base = json!({
        "text": "Hello world",
        "arr": json!([1, 2, 3]),
    });
    let rev1 = json!({
        "text": "Hello world",
    });
    let rev2 = json!({
        "text": "Hello world",
        "arr": json!([1, 2, 3]),
    });

    let mut merger = Merger::new(base, rev1, rev2).expect("failed to create Merger state object");
    let report = merger.merge();

    assert_eq!(report.status, false);
    assert!(report.conflicts.len() > 0);
}

#[test]
fn nested_object_states() {
    let base = json!({
        "project": "PROJ",
        "description": "Sample project used for testing purposes",
        "tasks": json!({
            "PROJ-1": json!({
                "title": "Test CLI",
                "description": "Test the task management CLI on local machines",
                "due": "12-12-2026",
                "priority": "HIGH",
                "status": "INCOMPLETE",
            }),
            "PROJ-2": json!({
                "title": "Test web interface",
                "description": "Test the task management web interface on multiple browsers",
                "due": "12-13-2026",
                "priority": "HIGH",
                "status": "INCOMPLETE",
            }),
            "PROJ-3": json!({
                "title": "Develop merger engine",
                "description": "Develop a three-way merger engine in Rust for project-as-code feature",
                "due": "12-20-2026",
                "priority": "HIGH",
                "status": "IN_PROGRESS",
            }),
        }),
    });
    let rev1 = json!({
        "project": "PROJ",
        "description": "Sample project used for testing and development purposes",
        "tasks": json!({
            "PROJ-1": json!({
                "title": "Test CLI",
                "description": "Test the task management CLI on local machines",
                "due": "12-13-2026",
                "priority": "HIGH",
                "status": "IN_PROGRESS",
            }),
            "PROJ-2": json!({
                "title": "Test web interface",
                "description": "Test the task management web interface on multiple browsers",
                "due": "12-13-2026",
                "priority": "HIGH",
                "status": "INCOMPLETE",
            }),
            "PROJ-3": json!({
                "title": "Develop merger engine",
                "description": "Develop a three-way merger engine in Rust for project-as-code feature",
                "due": "12-20-2026",
                "priority": "HIGH",
                "status": "IN_PROGRESS",
            }),
        }),
    });
    let rev2 = json!({
        "project": "PROJ",
        "description": "Sample project used purely for testing purposes",
        "tasks": json!({
            "PROJ-1": json!({
                "title": "Test CLI",
                "description": "Test the task management CLI on local machines",
                "due": "12-12-2026",
                "priority": "HIGH",
                "status": "INCOMPLETE",
            }),
            "PROJ-2": json!({
                "title": "Test web interface",
                "description": "Test the task management web interface on multiple browsers",
                "due": "12-13-2026",
                "priority": "HIGH",
                "status": "INCOMPLETE",
            }),
            "PROJ-3": json!({
                "title": "Develop merger engine",
                "description": "Develop a three-way merger engine in Rust for project-as-code feature",
                "due": "12-20-2026",
                "priority": "URGENT",
                "status": "COMPLETE",
            }),
        }),
    });

    let mut merger = Merger::new(base, rev1, rev2).expect("failed to create Merger state object");
    let report = merger.merge();

    assert_eq!(report.status, false);
    assert_eq!(report.conflicts.len(), 1);
}

#[test]
fn dotted_key_edit_is_not_lost() {
    let base = json!({
        "app.title": "Hello",
        "keep": 1,
    });
    let rev1 = json!({
        "app.title": "Hello v2",
        "keep": 1,
    });
    let rev2 = json!({
        "app.title": "Hello",
        "keep": 1,
    });

    let mut merger = Merger::new(base, rev1, rev2).expect("failed to create Merger state object");
    let report = merger.merge();

    assert_eq!(report.conflicts.len(), 0);
    assert_eq!(
        report.merged,
        json!({
            "app.title": "Hello v2",
            "keep": 1,
        })
    );
    assert_eq!(report.status, true);
}
