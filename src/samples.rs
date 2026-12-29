//! Made-up and hard cases, to look at: `felix-app samples <folder> [Chinese font files]`.
use crate::ahead::{Brief, Next};
use crate::designs::*;
use crate::reading::{Note, Quote, Seen, arrange, fits};
use crate::text::Fonts;

fn marked(note: bool, text: &str, page: &str) -> Option<Mark> { Some(Mark { note, text: text.into(), page: page.into(), id: String::new() }) }
fn next(l: &[[&str; 4]]) -> Vec<Next> {
    let f = Fonts::new(None);
    let all: Vec<Next> = l.iter().enumerate().map(|(at, [w, r, m, v])| Next { at, word: w.to_string(), base: w.to_string(), reading: r.to_string(), meaning: m.to_string(), vi: v.to_string() }).collect();
    all.into_iter().filter(|w| fits(w, &f)).take(8).collect()
}
fn brief(kind: &str, text: &str) -> Option<Brief> { Some(Brief { at: 0, kind: kind.into(), text: text.into() }) }
fn quote(text: &str, book: &str, author: &str) -> Quote { Quote { text: text.into(), book: book.into(), author: author.into(), mark: String::new() } }
fn seen(l: &[[&str; 3]]) -> Vec<Seen> { l.iter().map(|[w, s, v]| Seen { word: w.to_string(), sentence: s.to_string(), vi: v.to_string() }).collect() }
fn books(l: &[(&str, u32)]) -> Vec<(String, u32)> { l.iter().map(|(t, p)| (t.to_string(), *p)).collect() }

pub fn all() -> Vec<(&'static str, Card)> {
    let mut days = vec![0; 33];
    for (i, m) in [70, 95, 0, 45, 60, 90, 30, 55, 0, 100, 38, 50, 95, 46, 0, 60, 58, 45, 80, 0, 41, 65, 90, 35, 0, 55, 100, 48, 50, 72, 40, 85, 60].into_iter().enumerate() { days[i] = m }
    let coming = [
        ["lantern", "/ˈlæntən/", "a lamp you can carry", "đèn lồng"], ["hoarse", "/hɔːs/", "rough, of a voice", "khàn"],
        ["thicket", "/ˈθɪkɪt/", "a group of close bushes", "bụi rậm"], ["murmur", "/ˈmɜːmə/", "a soft, low sound", "tiếng rì rầm"],
        ["gangway", "/ˈɡæŋweɪ/", "a bridge onto a ship", "cầu lên tàu"], ["treasure", "/ˈtrɛʒə/", "a thing of great worth", "kho báu"],
        ["whereabouts", "/ˌweərəˈbaʊts/", "the place where someone is", "nơi ở hiện tại"], ["sodden", "/ˈsɒdn/", "wet all through", "ướt sũng"],
    ];
    let lately = seen(&[
        ["glow", "Far below them the harbour began to glow like a bed of old coals.", "rực sáng"], ["pebbles", "She filled both pockets with pebbles before the walk home.", "sỏi"],
        ["ferry", "The last ferry had left an hour ago, and nobody was on the pier.", "phà"], ["hinge", "The gate hung on one hinge and sang in the wind.", "bản lề"], ["maple", "An old maple stood where the road came down to the water.", ""],
        ["tide", "They waited for the tide to turn.", "thuỷ triều"], ["windmill", "Nobody had painted the windmill since the war.", "cối xay gió"], ["ember", "One ember was still red.", "than hồng"],
    ]);
    let quotes = vec![
        quote("Ai cũng có một bến tàu để trở về, chỉ là có người quên mất đường đi, còn có người thì chưa bao giờ rời khỏi nó.", "Đường về phía biển", "Lê An"),
        quote("A quiet garden is never empty: it is only waiting for someone who has time.", "The Quiet Garden", "A. Writer"),
        quote("Muốn đi xa thì phải biết ngồi yên.", "Những dòng sông nhỏ", "Trần Bình"),
    ];
    let shelf5 = books(&[("The Example", 34), ("Đường về phía biển", 61), ("A Map of Small Rivers", 6), ("Letters to a Gardener", 100), ("远山", 0)]);
    let base = Card {
        note: Note {
            books: shelf5.clone(), author: "A. Writer".into(), words: next(&coming), quotes: vec![quotes[1].clone()], seen: lately.clone(), cost: "0.08".into(), sign: "example.test".into(), updated: "2027/01/22 21:05".into(), top: None,
            brief: brief("previously", "An old keeper found a boat with nobody in it. A lamp was still warm on its floor. He hid the boat from the town, but a girl saw him do it. Now she stands at his door and wants to know why."),
        },
        rolling: Rolling { from: (2027, 7), to: (2028, 6), finished: 11, minutes: 11700, words: 860, learned: 212, streak: 10, months: [840, 540, 1080, 660, 960, 1320, 1200, 780, 1020, 1440, 1140, 720], monday: crate::days::parse("2028-05-15").unwrap(), days, finished_lately: 2 },
        shelf: books(&[("The Quiet Garden", 840), ("Đường về phía biển", 480), ("The Long Way Round", 1320), ("远山", 300), ("Letters to a Gardener", 660), ("Tides", 0), ("Mùa nước nổi", 720), ("A House of Salt", 1080), ("小城的冬天", 540), ("North of Here", 360), ("Small Hours", 600)]),
        now: Some(Now { title: "A Map of Small Rivers".into(), author: "J. Doe".into(), percent: 64, minutes: 545, days: 9, words: 86, left: Some(310), mark: marked(true, "Same river as in chapter two? She never says its name. Look at the map again.", "133"), seen: vec![] }),
        notice: None,
    };
    let with = |n: Note| Card { note: n, ..base.clone() };
    let more: Vec<Quote> = quotes.iter().cloned().chain([
        quote("The sea keeps no letters, so we wrote ours on the backs of old maps and sent them inland.", "Letters to a Gardener", "Clara Example"),
        quote("山不走过来，我们就走过去；路远一点，也没有关系。", "远山", "林远"),
        quote("What you carry every day stops being heavy and starts being you, until someone kind asks to hold it for a while.", "Tides", ""),
        quote("Rain first, then the garden.", "The Quiet Garden", "A. Writer"),
    ]).collect();
    let mut rotated = shelf5.clone();
    rotated.rotate_right(1);
    let chinese = with(Note {
        brief: brief("previously", "老人在海边看到一条没有人的小船，船上的灯还是热的。他把船藏了起来，可是一个小女孩看见了。现在她站在门口，想知道为什么。"),
        books: rotated,
        words: next(&[
            ["灯笼", "dēnglong", "用纸或布做的灯", "đèn lồng"], ["沙哑", "shāyǎ", "声音低，不清楚", "khàn khàn"], ["码头", "mǎtóu", "船停靠的地方", "bến tàu"], ["慢吞吞", "màntūntūn", "很慢的样子", "chậm rì rì"],
            ["绿油油", "lǜyóuyóu", "很绿，很好看", "xanh mướt"], ["徘徊", "páihuái", "走来走去", "đi đi lại lại"], ["不知所措", "bùzhī suǒcuò", "不知道应该怎么做才好", "lúng túng"], ["潮湿", "cháoshī", "水分很多", "ẩm ướt"],
        ]),
        quotes: vec![quote("山不走过来，我们就走过去；路远一点，也没有关系。", "远山", "林远")],
        seen: seen(&[["突然", "天突然黑了，外面开始下大雨，路上一个人也没有。", "đột nhiên"], ["觉得", "他觉得这个地方很熟悉。", "cảm thấy"], ["奇怪", "门口站着一个奇怪的老人。", "kỳ lạ"], ["安静", "晚上的山里非常安静。", "yên tĩnh"], ["意思", "她不明白这句话的意思。", "ý nghĩa"]]),
        ..base.note.clone()
    });
    let vietnamese = with(Note { books: books(&[("Đường về phía biển", 61), ("The Example", 34), ("Tides", 2)]), words: vec![], quotes: more.clone(), brief: brief("previously", "Ông Tư giữ hải đăng đã hai mươi năm. Đêm qua đèn tắt, và có người gõ cửa. Đó là em trai ông, người mà cả làng tưởng đã mất ngoài biển."), ..base.note.clone() });
    let long_words = with(Note {
        books: books(&[("Những ngày rất dài ở một thị trấn nhỏ miền Trung không ai còn nhớ tên", 100), ("The Unreasonable and Entirely Unnecessary History of Umbrellas", 99), ("Pneumonoultramicroscopicsilicovolcanoconiosis", 1), ("一个很长很长很长的故事和它的第二个名字", 45), ("X", 0)]),
        words: next(&[
            ["incomprehensible", "/ɪnˌkɒmprɪˈhɛnsɪb(ə)l/", "impossible to understand at all", "không thể hiểu nổi"], ["notwithstanding", "/ˌnɒtwɪðˈstændɪŋ/", "in spite of what was just said", "mặc dù, bất chấp điều đó"],
            ["conscientiousness", "/ˌkɒnʃɪˈɛnʃəsnəs/", "taking great care with one's work", "tính tận tâm, chu đáo"], ["unquestioningly", "/ʌnˈkwɛstʃənɪŋli/", "without asking or doubting", "một cách mù quáng"],
            ["characteristically", "/ˌkærəktəˈrɪstɪk(ə)li/", "too long to stand beside its sound", "x"], ["counterbalanced", "/ˌkaʊntəˈbælənst/", "made equal by a weight across", "được làm cho cân bằng"],
            ["straightforward", "/ˌstreɪtˈfɔːwəd/", "simple and easy to understand", "đơn giản, thẳng thắn"], ["wholeheartedly", "/ˌhəʊlˈhɑːtɪdli/", "with all one's heart and mind", "hết lòng, toàn tâm toàn ý"], ["disembarkation", "/ˌdɪsɛmbɑːˈkeɪʃn/", "the act of leaving a big ship", "việc rời tàu, lên bờ"],
        ]),
        quotes: vec![quote("Nothing is quite as heavy as the umbrella you carried all day and didn't need & \"left\" on <the> bus.", "The Unreasonable and Entirely Unnecessary History of Umbrellas", "Bartholomew Featherstonehaugh-Cholmondeley")],
        seen: seen(&[
            ["incomprehensibilities", "…because of the endless incomprehensibilities & <odd> \"marks\" he'd written down, page after page, in a hand that nobody else in the house could read.", "những điều không thể nào hiểu nổi được đâu nhé"], ["a", "a", ""], ["gone", "The word is not in its sentence.", "đi mất"],
        ]),
        brief: brief("previously", "The Commissioner of Public Umbrellas, who had not slept since Wednesday, opened the great book and read out every name. Nobody answered. Bartholomew Featherstonehaugh-Cholmondeley was missing, and so was the oldest umbrella. Someone in the hall had begun to laugh."),
        ..base.note.clone()
    });
    let few = with(Note { words: next(&coming[..3]), ..base.note.clone() });
    let offline = Card { notice: Some("Not synced since Monday".into()), ..with(Note { words: vec![], quotes: vec![], brief: None, seen: seen(&[]).into_iter().chain(lately.iter().map(|s| Seen { vi: String::new(), ..s.clone() })).collect(), ..base.note.clone() }) };
    let no_quotes = with(Note { quotes: vec![], ..base.note.clone() });
    let one_book = Card { notice: Some("Not synced since 28 December".into()), ..with(Note { books: books(&[("Tides", 12)]), ..base.note.clone() }) };
    let no_books = with(Note { books: vec![], words: vec![], ..base.note.clone() });
    let begun = with(Note { books: books(&[("The Example", 0), ("Tides", 100), ("远山", 100)]), brief: brief("next", "Mara is twelve and lives with her uncle at the end of the pier. Tonight a ship comes in without any lights. Her uncle knows its name, and he locks the door."), ..base.note.clone() });
    let protected = with(Note { words: vec![], brief: None, quotes: more.clone(), ..base.note.clone() });
    let no_brief = with(Note { brief: None, quotes: more[1..].to_vec(), ..base.note.clone() });
    let one_lookup = with(Note { seen: lately[..1].to_vec(), ..base.note.clone() });
    let only_brief = with(Note { words: vec![], quotes: vec![], seen: lately[..2].to_vec(), ..base.note.clone() });
    // The first days of a year, not long after the start.
    let january = Rolling { from: (2026, 2), to: (2027, 1), minutes: 285, words: 23, streak: 1, months: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 235, 50], monday: crate::days::parse("2026-11-30").unwrap(), days: [vec![0; 28], vec![40, 75, 25, 95, 50]].concat(), ..Default::default() };
    let nothing = Card { rolling: Rolling { minutes: 0, words: 0, streak: 0, months: [0; 12], days: vec![0; 29], ..january.clone() }, note: Note { books: books(&[("Tides", 0)]), ..Default::default() }, now: Some(Now { title: "Tides".into(), ..Default::default() }), ..Default::default() };
    let many = Card { note: Note::default(), shelf: (1..=40).map(|n| (format!("Book number {n} with a long name"), n * 40)).collect(), rolling: Rolling { finished: 40, words: 12345, minutes: 99999, streak: 104, ..base.rolling.clone() }, ..base.clone() };
    let now = base.now.clone().unwrap();
    let book = |n: Now| Some(n);
    let begun = Card { rolling: january, shelf: vec![], now: book(Now { title: "The Quiet Garden".into(), author: "A. Writer".into(), percent: 12, minutes: 50, days: 2, words: 9, left: None, mark: marked(false, "The gate had no lock, and never had one. People simply knew when to knock.", "18"), seen: vec![] }), ..begun };
    let no_quotes = Card { now: book(Now { percent: 38, mark: None, seen: ["lantern", "hoarse", "thicket", "灯笼", "murmur", "gangway", "treasure", "whereabouts", "sodden", "incomprehensible", "notwithstanding", "wholeheartedly"].map(String::from).to_vec(), ..now.clone() }), shelf: base.shelf[..3].to_vec(), ..no_quotes };
    let few = Card { now: book(Now { percent: 100, left: None, mark: marked(false, "A river does not hurry past a stone. It has already found the way around.", ""), ..now.clone() }), ..few };
    let chinese = Card { now: book(Now { title: "远山".into(), author: "林远".into(), percent: 85, left: Some(45), mark: marked(false, "山不走过来，我们就走过去；路远一点，也没有关系。", "7"), ..now.clone() }), shelf: base.shelf[..5].to_vec(), ..chinese };
    let long_words = Card { now: book(Now { title: "The Unreasonable and Entirely Unnecessary History of Umbrellas & <Other> Things Nobody Needs".into(), author: "Bartholomew Featherstonehaugh-Cholmondeley".into(), percent: 99, minutes: 12000, days: 214, words: 2043, left: Some(120), mark: marked(true, &"Nothing is quite as heavy as the umbrella you carried all day and didn't need. ".repeat(2), "xxi"), ..now.clone() }), ..long_words };
    let vietnamese = Card { now: book(Now { title: "Những ngày rất dài ở một thị trấn nhỏ".into(), author: "Trần Bình".into(), percent: 0, left: None, mark: marked(false, "Muốn đi xa thì phải biết ngồi yên.", "2"), ..now }), ..vietnamese };
    let mut all = vec![("begun", begun), ("protected", protected), ("nobrief", no_brief), ("onelookup", one_lookup), ("onlybrief", only_brief), ("english", base), ("chinese", chinese), ("vietnamese", vietnamese), ("long", long_words), ("few", few), ("offline", offline), ("noquotes", no_quotes), ("onebook", one_book), ("nobooks", no_books), ("nothing", nothing), ("many", many)];
    let f = Fonts::new(None);
    for (_, c) in &mut all { let q = std::mem::take(&mut c.note.quotes); c.note = arrange(std::mem::take(&mut c.note), q, &f) }
    all
}
