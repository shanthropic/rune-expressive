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
pub static CREATE: Icon = Icon {
    name: "create",
    view: 24.0,
    body: r#"<path stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" d="M12 5V19M5 12H19"/>"#,
};
pub static EDIT: Icon = Icon {
    name: "edit",
    view: 24.0,
    body: r#"<path stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round" d="M4 20L8.5 19L20 7.5L16.5 4L5 15.5ZM14.5 6L18 9.5"/>"#,
};
pub static SHARE: Icon = Icon {
    name: "share",
    view: 24.0,
    body: r#"<path stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round" d="M12 16V4M7 9L12 4L17 9M5 20H19"/>"#,
};
pub static ARCHIVE: Icon = Icon {
    name: "archive",
    view: 24.0,
    body: r#"<path stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round" d="M4 5H20V10H4ZM6 10V20H18V10M10 15H14"/>"#,
};
pub static CLOSE: Icon = Icon {
    name: "close",
    view: 24.0,
    body: r#"<path stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" d="M5 5L19 19M5 19L19 5"/>"#,
};

pub static RIDGE: Icon = Icon {
    name: "ridge",
    view: 24.0,
    body: r#"<path stroke="currentColor" stroke-width="1.8" fill="none" stroke-linejoin="round" d="M2 19L10 5L15 14L18 10L22 19ZM7 10L10 12L13 10"/>"#,
};
pub static ROUTE: Icon = Icon {
    name: "route",
    view: 24.0,
    body: r#"<g stroke="currentColor" stroke-width="1.8" fill="none"><circle cx="5" cy="19" r="2.5"/><circle cx="19" cy="5" r="2.5"/><path d="M7.5 19H16a3.5 3.5 0 0 0 0-7H8a3.5 3.5 0 0 1 0-7H16.5"/></g>"#,
};
pub static MORE: Icon = Icon {
    name: "route-options",
    view: 24.0,
    body: r#"<g fill="currentColor"><circle cx="12" cy="5" r="2"/><circle cx="12" cy="12" r="2"/><circle cx="12" cy="19" r="2"/></g>"#,
};
pub static REVERSE: Icon = Icon {
    name: "reverse-route",
    view: 24.0,
    body: r#"<path stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" fill="none" d="M4 8H20L16 4M20 16H4L8 20"/>"#,
};
pub static EXPAND: Icon = Icon {
    name: "expand",
    view: 24.0,
    body: r#"<path stroke="currentColor" stroke-width="2" fill="none" stroke-linejoin="round" stroke-linecap="round" d="M6 9L12 15L18 9"/>"#,
};
pub static COLLAPSE: Icon = Icon {
    name: "collapse",
    view: 24.0,
    body: r#"<path stroke="currentColor" stroke-width="2" fill="none" stroke-linejoin="round" stroke-linecap="round" d="M6 15L12 9L18 15"/>"#,
};
pub static CHECK: Icon = Icon {
    name: "check",
    view: 24.0,
    body: r#"<path stroke="currentColor" stroke-width="2.5" fill="none" stroke-linejoin="round" stroke-linecap="round" d="M4 12L10 18L20 6"/>"#,
};
pub static GRIP: Icon = Icon {
    name: "packing-grip",
    view: 24.0,
    body: r#"<path stroke="currentColor" stroke-width="3.2" stroke-linecap="round" d="M9 6h0M15 6h0M9 12h0M15 12h0M9 18h0M15 18h0"/>"#,
};
pub static PACK: [Icon; 2] = [
    Icon {
        name: "pack",
        view: 24.0,
        body: r#"<rect x="4" y="4" width="16" height="16" rx="3" stroke="currentColor" stroke-width="2" fill="none"/>"#,
    },
    Icon {
        name: "packed",
        view: 24.0,
        body: r#"<g stroke="currentColor" stroke-width="2" fill="none"><rect x="4" y="4" width="16" height="16" rx="3"/><path stroke-linecap="round" stroke-linejoin="round" d="M8 12L11 15L16 9"/></g>"#,
    },
];

pub static RAIL_MENU: Icon = Icon {
    name: "rail-menu",
    view: 24.0,
    body: r#"<path stroke="currentColor" stroke-width="2" stroke-linecap="round" d="M4 6H20M4 12H16M4 18H20"/>"#,
};
pub static CAMP: Icon = Icon {
    name: "camp",
    view: 24.0,
    body: r#"<path stroke="currentColor" stroke-width="1.8" fill="none" stroke-linejoin="round" stroke-linecap="round" d="M10 3L21 20H3L14 3M8 20L12 13L16 20"/>"#,
};

pub static PEAKS: Icon = Icon {
    name: "guide-peaks",
    view: 120.0,
    body: r#"<g fill="currentColor">
        <circle cx="60" cy="60" r="58" opacity=".09"/>
        <circle cx="82" cy="37" r="16" opacity=".48"/>
        <path d="M8 89L45 24L82 89Z"/>
        <path d="M35 90L78 53L112 90Z" opacity=".56"/>
        <path d="M29 98H88M43 105H71" stroke="currentColor" stroke-width="4" stroke-linecap="round"/>
    </g>"#,
};
pub static TENT: Icon = Icon {
    name: "guide-tent",
    view: 120.0,
    body: r#"<g fill="currentColor">
        <circle cx="60" cy="60" r="58" opacity=".09"/>
        <path d="M49 16A16 16 0 1 0 63 40A19 19 0 0 1 49 16Z" opacity=".6"/>
        <path d="M71 60L89 22L106 60H100L112 85H66L78 60Z" opacity=".35"/>
        <path d="M9 91L37 50L64 91H50L37 69L24 91ZM42 50H68L95 91H69Z"/>
        <path d="M40 99H82" stroke="currentColor" stroke-linecap="round" stroke-width="4"/>
    </g>"#,
};
pub static SHORE: Icon = Icon {
    name: "guide-shore",
    view: 120.0,
    body: r#"<g fill="currentColor">
        <circle cx="60" cy="60" r="58" opacity=".09"/>
        <circle cx="62" cy="49" r="24" opacity=".36"/>
        <path d="M7 70Q23 37 51 59L64 70ZM58 70Q91 31 113 70Z"/>
        <path d="M17 79H51M64 79H103M31 88H83M45 97H67" fill="none" stroke="currentColor" stroke-width="5" stroke-linecap="round"/>
    </g>"#,
};
