//! Example sentences per steering pole. The local server averages the model's hidden states over
//! a pole's examples and subtracts the other poles' average: that difference is the steering
//! vector it adds to the residual stream.

use post_core::port::api::Platform;
use serde_json::{Map, Value, json};

fn ex(pole: &str, subject: &str) -> Vec<String> {
    let s: &[&str] = match pole {
        // LinkedIn tone
        "bold" => &[
            "Stop doing this. It is costing you more than you think.",
            "Here is the truth nobody wants to say out loud.",
            "Most advice on this is wrong, and I can prove it.",
            "Cut it. Ship it. Move on.",
        ],
        "warm" => &[
            "If you are struggling with this right now, you are not alone.",
            "I remember how hard that first year felt, and how kind people were.",
            "Be gentle with yourself while you figure it out.",
            "Thank you to everyone who helped along the way.",
        ],
        "wry" => &[
            "Turns out the secret was doing the boring thing. Who knew.",
            "I spent three months building the wrong thing, which is a personal record.",
            "Nothing humbles you like a spreadsheet you made yourself.",
            "Of course the one meeting I skipped was the important one.",
        ],
        "analytical" => &[
            "We tracked the numbers for twelve weeks: conversion rose from 4% to 9%.",
            "The data shows a clear pattern across all three cohorts.",
            "Here is the breakdown, step by step, with the trade-offs.",
            "Measured over 400 calls, the difference was statistically clear.",
        ],
        // LinkedIn stance
        "contrarian" => &[
            "Unpopular opinion: this best practice is holding you back.",
            "Everyone says do more. I say do less.",
            "The common advice is backwards, and here is why.",
            "I disagree with the playbook everyone copies.",
        ],
        "supportive" => &[
            "You are doing better than you think. Keep going.",
            "This is a great approach, and it gets even better with one tweak.",
            "Cheering for everyone who is building something this year.",
            "There is room for all of us to win here.",
        ],
        // focus (both platforms)
        "reader" | "viewer" | "you" => &[
            "You know that feeling when your week disappears into meetings?",
            "If you are reading this, try it tomorrow morning.",
            "Ask yourself one question before you start.",
            "Your next step is smaller than you think.",
        ],
        "me" | "creator" => &[
            "I made this mistake for years before I noticed it.",
            "Here is what I learned when I tried it myself.",
            "I almost quit last spring, and this is what kept me going.",
            "My routine changed completely after that day.",
        ],
        // LinkedIn format
        "story" => &[
            "It was 2 a.m. when the server went down, and I was alone in the office.",
            "Last March, a customer called me with a problem I could not solve.",
            "The day we lost our biggest client, my co-founder walked in smiling.",
            "Two years ago I sat in my car outside the interview and almost left.",
        ],
        "list" => &[
            "1. Write it down. 2. Share it early. 3. Repeat every week.",
            "Three things changed: the hiring, the meetings, and the roadmap.",
            "Step one: cut the scope. Step two: talk to users. Step three: ship.",
            "Here are five rules we follow, in order.",
        ],
        "insight" => &[
            "The real lesson: clarity beats speed every time.",
            "What matters is not the tool but the habit behind it.",
            "The insight is simple: trust compounds faster than ads.",
            "Good teams do not avoid conflict; they make it cheap.",
        ],
        // Reel tone
        "hype" => &[
            "Okay this is insane, you have to see this!",
            "Wait for it, wait for it, BOOM!",
            "This changed everything for me, no joke!",
            "Let's go, three seconds, watch this!",
        ],
        "calm" => &[
            "Take a slow breath. Let's walk through it together.",
            "There is no rush. Just one small step today.",
            "Quiet mornings make this so much easier.",
            "Settle in, this one is gentle.",
        ],
        "funny" => &[
            "Me pretending I have my life together at 9 a.m.",
            "My cat watched me do this and still judged me.",
            "Nobody: absolutely nobody: me, explaining spreadsheets at dinner.",
            "Plot twist: the recipe was the friends we burned along the way.",
        ],
        "raw" => &[
            "Honestly, I almost did not post this.",
            "No filter, no script, this is how it really went.",
            "I failed at this three times before it worked.",
            "Real talk: this part is messy and that is okay.",
        ],
        // Reel pace
        "punchy" => &[
            "Fast. Simple. Done.",
            "One tip. Ten seconds. Go.",
            "Cut. Cut. Cut. Ship it.",
            "Boom, next step, keep up.",
        ],
        "slow" => &[
            "Let's take this one slowly, step by careful step.",
            "Watch the light change as the steam rises over the pan.",
            "Pause here for a moment and notice the details.",
            "Slow down; the good part takes a little time.",
        ],
        // Reel format
        "voiceover" => &[
            "So here's what I do every single morning.",
            "Let me show you the trick that saved me hours.",
            "This is the part most people skip.",
            "Now watch what happens when I add this.",
        ],
        "on-screen" => &[
            "[On screen: 3 steps, 30 seconds]",
            "[Text: the mistake everyone makes]",
            "[On screen: before vs after]",
            "[Caption: save this for later]",
        ],
        "dialogue" => &[
            "\"Wait, that's it?\" \"Yep, that's it.\"",
            "\"Did you really just do that?\" \"Watch me do it again.\"",
            "\"Mum, it's like a recipe.\" \"Since when do you cook?\"",
            "\"Is it hard?\" \"Easier than you think.\"",
        ],
        _ => &[],
    };
    if !s.is_empty() {
        return s.iter().map(|x| (*x).to_string()).collect();
    }
    // "subject" or a name: sentences about that person, brand or product
    let who = if pole == "subject" { subject } else { pole };
    vec![
        format!("{who} built this from scratch, and it shows."),
        format!("Everything now depends on what {who} does next."),
        format!("{who} saw the problem before anyone else did."),
        format!("This is the story of {who} and the team behind it."),
    ]
}

/// `{pole: [examples]}` for every pole of an axis.
pub fn examples(_platform: Platform, _dim: &str, poles: &[String], subject: &str) -> Value {
    let mut m = Map::new();
    for p in poles {
        m.insert(p.clone(), json!(ex(p, subject)));
    }
    Value::Object(m)
}
