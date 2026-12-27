//! Vietnamese name order and accent-insensitive matching used by contacts and guests.

use vietcalendar_desktop::people::{compare_vietnamese_name, matches_vi};

/// TC_CONT_03: sorted by given name in the Vietnamese alphabet.
#[test]
fn contacts_sort_by_given_name() {
    let mut names = vec![
        "Vũ Văn Dũng",
        "Lê Hoàng Ân",
        "Đỗ Minh Đức",
        "Trần Thị Ánh",
        "Phạm Đức Bình",
        "Nguyễn Văn An",
    ];
    names.sort_by(|a, b| compare_vietnamese_name(a, b));
    assert_eq!(
        names,
        [
            "Nguyễn Văn An",
            "Trần Thị Ánh",
            "Lê Hoàng Ân",
            "Phạm Đức Bình",
            "Vũ Văn Dũng",
            "Đỗ Minh Đức",
        ]
    );
}

/// TC_CONT_02: suggestions match with and without accents.
#[test]
fn people_match_with_and_without_accents() {
    for query in ["anh", "ánh", "tran thi", "Trần Thị"] {
        assert!(
            matches_vi(query, &["Trần Thị Ánh", "a@example.com"]),
            "{query}"
        );
    }
    assert!(matches_vi("duc", &["Đỗ Minh Đức"]));
    assert!(!matches_vi("binh", &["Đỗ Minh Đức"]));
}
