use rune::Icon;

macro_rules! toggle {
    ($name:literal, $path:literal) => {
        [Icon {
            name: $name,
            view: 24.0,
            body: concat!(r#"<path fill="none" stroke="currentColor" stroke-linejoin="round" stroke-width="1.9" d=""#, $path, r#""/>"#),
        }, Icon {
            name: concat!($name, "-active"),
            view: 24.0,
            body: concat!(r#"<path fill="currentColor" stroke="currentColor" stroke-linejoin="round" d=""#, $path, r#""/>"#),
        }]
    };
}

pub static ICONS: [[Icon; 2]; 4] = [
    toggle!(
        "heart",
        "M12 21C9 18 2 14 2 8.5A5.5 5.5 0 0 1 12 5.5A5.5 5.5 0 0 1 22 8.5C22 14 15 18 12 21Z"
    ),
    toggle!("bookmark", "M6 3H18V21L12 17L6 21Z"),
    toggle!(
        "star",
        "M12 2L15 9L22 9L16.5 14L18.5 21L12 17L5.5 21L7.5 14L2 9L9 9Z"
    ),
    toggle!(
        "bell",
        "M4 17Q6 14 6 10A6 6 0 0 1 18 10Q18 14 20 17ZM10 20Q12 23 14 20"
    ),
];

pub static PLAY: Icon = Icon {
    name: "play",
    view: 24.0,
    body: r#"<path fill="currentColor" d="M6 3L21 12L6 21Z"/>"#,
};
pub static PAUSE: Icon = Icon {
    name: "pause",
    view: 24.0,
    body: r#"<path fill="currentColor" d="M5 4H10V20H5ZM14 4H19V20H14Z"/>"#,
};
pub static SHUFFLE: Icon = Icon {
    name: "shuffle",
    view: 24.0,
    body: r#"<path stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round" d="M3 6H6L9 9M14 15L17 18H21M18 15L21 18L18 21M3 18H6L17 6H21M18 3L21 6L18 9"/>"#,
};
