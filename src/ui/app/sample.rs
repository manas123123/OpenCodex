//! Synthetic UI fixtures; never read or write the user's Codex history.

pub(super) struct SampleChat {
    pub id: &'static str,
    pub title: &'static str,
    pub project: &'static str,
    pub time: &'static str,
    pub prompt: &'static str,
    pub response: &'static str,
    pub tool: &'static str,
    pub detail: &'static str,
}

pub(super) const CHATS: [SampleChat; 4] = [
    SampleChat {
        id: "chat-native-shell",
        title: "Build a native chat shell",
        project: "OpenCodex",
        time: "Now",
        prompt: "Build the smallest native desktop interface for conversations. Keep the UI focused and the module boundaries clear.",
        response: "I’ve shaped the first pass around three regions: a compact chat list, a readable conversation surface, and a composer that stays anchored at the bottom. The App Server can remain the authority for every real conversation and turn.",
        tool: "Inspect project structure",
        detail: "Read the Rust entry point and current UI modules",
    },
    SampleChat {
        id: "chat-protocol",
        title: "Review the App Server boundary",
        project: "OpenCodex",
        time: "Yesterday",
        prompt: "Keep the desktop frontend separate from the official Codex App Server.",
        response: "The frontend can own navigation and presentation while the App Server owns agent turns, tools, approvals, and saved conversation data. A focused transport boundary keeps protocol changes out of the views.",
        tool: "Inspect protocol schema",
        detail: "Compared the installed schema with the Rust client sources",
    },
    SampleChat {
        id: "chat-typography",
        title: "Polish Windows typography",
        project: "Design review",
        time: "Mon",
        prompt: "Make the interface feel native and readable on Windows.",
        response: "The gallery established a quiet surface hierarchy, Inter for the interface, and Ioskeley Mono for code. This layout keeps content more spacious than the surrounding controls.",
        tool: "Inspect design tokens",
        detail: "Reviewed light and dark semantic colors",
    },
    SampleChat {
        id: "chat-performance",
        title: "Measure the first UI build",
        project: "Performance",
        time: "Last week",
        prompt: "Track the frontend’s RAM, CPU, disk, and response time as we build it.",
        response: "We’ll measure release builds continuously and distinguish the native frontend from the complete process tree once App Server integration begins. Early samples are checkpoints, not final targets.",
        tool: "Record baseline method",
        detail: "Defined frontend and whole-process measurements",
    },
];
