//! Made-up and hard cases, to look at: `felix-app samples <folder> [Chinese font files]`.
use crate::designs::*;

fn s(a: &str, b: &str, c: &str) -> [String; 3] { [a.into(), b.into(), c.into()] }
fn pairs(l: &[(&str, &str)]) -> Vec<(String, String)> { l.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() }

pub fn all() -> Vec<(&'static str, Card)> {
    let mut days = vec![0; 31];
    for (i, m) in [35, 0, 62, 80, 90, 74, 55, 0, 48, 52, 77, 20, 40, 33, 95, 28, 46, 90, 45, 0, 70, 58].into_iter().enumerate() { days[i] = m }
    let base = Card {
        word: "lighthouse".into(),
        sentence: s("They walked along the shore until the light of the old ", "lighthouse", " was only a thin line on the water."),
        book: Book { title: "The Example".into(), author: "A. Writer".into(), percent: 34, cover: None },
        others: pairs(&[("glow", ""), ("lantern", "đèn lồng"), ("shimmering", ""), ("meadow", "đồng cỏ"), ("maple", "")]),
        repeated: vec![("pebble".into(), 3), ("fern".into(), 3), ("wander".into(), 3)],
        night: ["lighthouse", "glow", "shimmering", "thunderstorm", "northern", "snowflake", "meadow", "lantern", "windmill", "maple", "tide"].map(String::from).to_vec(),
        night_label: "Last night".into(), night_count: 26, night_book: "The Example".into(),
        year: Year { label: "2027".into(), finished: 6, minutes: 2710, words: 412, learned: 38, months: [640, 420, 310, 0, 510, 830, 0, 0, 0, 0, 0, 0], month: 5 },
        month: Month { name: "January".into(), days, starts: 4, finished: 2 },
        shelf: ["Đường về phía biển", "The Quiet Garden", "远山", "A Map of Small Rivers", "Letters to a Gardener", "Tides"].map(String::from).to_vec(),
        reading_now: Book { title: "The Example".into(), author: "A. Writer".into(), percent: 34, cover: None },
        seed: 20261229,
        ..Default::default()
    };
    let studied = Card { meaning: "ngọn hải đăng (tháp có đèn dẫn đường cho tàu thuyền)".into(), reading: "/ˈlaɪthaʊs/".into(), notice: Some("Not synced since Monday".into()), ..base.clone() };
    let vietnamese = Card {
        word: "nghiêng ngả".into(),
        sentence: s("Những chuyến xe cũ kỹ chở đầy khách cứ thế ", "nghiêng ngả", " đi qua những khúc cua gấp, bụi đường cuốn lên mù mịt phía sau, chẳng ai buồn nói với ai một lời…"),
        meaning: "lắc lư, không vững".into(),
        book: Book { title: "Những ngày rất dài ở một thị trấn nhỏ miền Trung không ai còn nhớ tên".into(), author: "Nguyễn Thị Phương Uyên và nhiều tác giả khác".into(), percent: 100, cover: None },
        seed: 7, ..base.clone()
    };
    let chinese = Card {
        word: "觉得".into(), sentence: s("我", "觉得", "这本书很有意思。"), meaning: "cảm thấy, nghĩ rằng".into(), reading: "jué de · giác đắc".into(),
        book: Book { title: "远山".into(), author: "林远".into(), percent: 61, cover: None }, seed: 99,
        night: ["觉得", "意思", "已经", "突然"].map(String::from).to_vec(), night_book: "远山".into(), night_count: 4, night_label: "Yesterday".into(), ..base.clone()
    };
    let long = Card {
        word: "incomprehensibilities".into(), sentence: s("…because of the endless ", "incomprehensibilities", " & <odd> \"marks\" he'd written down, page after page, in a hand that nobody else in the house could read, least of all…"),
        repeated: vec![], shelf: (1..=15).map(|n| format!("Book number {n} with a long name")).collect(), year: Year { label: "Since 28 December".into(), ..base.year.clone() }, seed: 4, ..base.clone()
    };
    let nothing = Card { year: Year { label: "2028".into(), ..Default::default() }, month: Month { name: "September".into(), days: vec![0; 30], starts: 6, finished: 0 }, ..Default::default() };
    vec![("plain", base), ("studied", studied), ("vietnamese", vietnamese), ("chinese", chinese), ("long", long), ("nothing", nothing)]
}
