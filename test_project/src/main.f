# external function printf(msg: string, ...): void;
# public struct Vec2 {
#     x: int,
#     y: int,
# }
# public struct Color {
#     r: int,
#     g: int,
#     b: int,
# }
# public struct Person {
#     age: int,
#     name: string,
#     height_cm: int,
#     mood: string,
#     day: string,
# }
# public struct Item {
#     id: int,
#     name: string,
#     count: int,
# }
# public struct Inventory {
#     items: array<Item, 16>,
#     length: int,
# }
# public struct Score {
#     name: string,
#     value: int,
# }
# public struct Stats {
#     min: int,
#     max: int,
#     sum: int,
#     avg: int,
#     grade: string,
# }
# public struct TextLine {
#     text: string,
#     length: int,
# }
# public struct TextDocument {
#     lines: array<TextLine, 16>,
#     count: int,
# }

# public function add(a: int, b: int): int {
#     const int r = a + b;
#     return r;
# }
# public function sub(a: int, b: int): int {
#     const int r = a - b;
#     return r;
# }
# public function mul(a: int, b: int): int {
#     const int r = a * b;
#     return r;
# }
# public function divi(a: int, b: int): int {
#     const int r = a / b;
#     return r;
# }
# public function clamp(value: int, lo: int, hi: int): int {
#     const int res = value;
#     if (res < lo) {
#         res = lo;
#     }
#     if (res > hi) {
#         res = hi;
#     }
#     return res;
# }
# public function abs_i(v: int): int {
#     if (v < 0) {
#         return 0 - v;
#     }
#     return v;
# }

# public function make_vec2(x: int, y: int): Vec2 {
#     const Vec2 v = Vec2 { x: x, y: y };
#     return v;
# }
# public function add_vec2(a: Vec2, b: Vec2): Vec2 {
#     const Vec2 r = Vec2 { x: a.x + b.x, y: a.y + b.y };
#     return r;
# }
# public function dist2(v: Vec2): int {
#     const int yy = v.y * v.y;
#     const int xx = v.x * v.x;
#     const int s = xx + yy;
#     return s;
# }

# public function make_color(r: int, g: int, b: int): Color {
#     const Color c = Color { r: r, g: g, b: b };
#     return c;
# }
# public function normalize_color(c: Color): Color {
#     c.r = clamp(c.r, 0, 255);
#     c.g = clamp(c.g, 0, 255);
#     c.b = clamp(c.b, 0, 255);
#     return c;
# }

# public function empty_inventory(): Inventory {
#     const Item i0 = Item { id: 0, name: "none", count: 0 };
#     const Item i1 = Item { id: 0, name: "none", count: 0 };
#     const Item i2 = Item { id: 0, name: "none", count: 0 };
#     const Item i3 = Item { id: 0, name: "none", count: 0 };
#     const Item i4 = Item { id: 0, name: "none", count: 0 };
#     const Item i5 = Item { id: 0, name: "none", count: 0 };
#     const Item i6 = Item { id: 0, name: "none", count: 0 };
#     const Item i7 = Item { id: 0, name: "none", count: 0 };
#     const Item i8 = Item { id: 0, name: "none", count: 0 };
#     const Item i9 = Item { id: 0, name: "none", count: 0 };
#     const Item i10 = Item { id: 0, name: "none", count: 0 };
#     const Item i11 = Item { id: 0, name: "none", count: 0 };
#     const Item i12 = Item { id: 0, name: "none", count: 0 };
#     const Item i13 = Item { id: 0, name: "none", count: 0 };
#     const Item i14 = Item { id: 0, name: "none", count: 0 };
#     const Item i15 = Item { id: 0, name: "none", count: 0 };

#     const array<Item, 16> arr = {
#         i0, i1, i2, i3,
#         i4, i5, i6, i7,
#         i8, i9, i10, i11,
#         i12, i13, i14, i15
#     };

#     const Inventory inv = Inventory {
#         items: arr,
#         length: 0,
#     };

#     return inv;
# }
# public function fill_inventory(): Inventory {
#     const Inventory inv = empty_inventory();

#     const Item a = Item { id: 1, name: "Sword", count: 1 };
#     const Item b = Item { id: 2, name: "Shield", count: 1 };
#     const Item c = Item { id: 3, name: "Potion", count: 3 };
#     const Item d = Item { id: 4, name: "Gem", count: 5 };

#     inv.items[0] = a;
#     inv.items[1] = b;
#     inv.items[2] = c;
#     inv.items[3] = d;

#     inv.length = 4;

#     return inv;
# }
# public function inv_count(inv: Inventory): int {
#     const int s = 0;

#     if (inv.items[0].count > 0) { s = s + inv.items[0].count; }
#     if (inv.items[1].count > 0) { s = s + inv.items[1].count; }
#     if (inv.items[2].count > 0) { s = s + inv.items[2].count; }
#     if (inv.items[3].count > 0) { s = s + inv.items[3].count; }
#     if (inv.items[4].count > 0) { s = s + inv.items[4].count; }
#     if (inv.items[5].count > 0) { s = s + inv.items[5].count; }
#     if (inv.items[6].count > 0) { s = s + inv.items[6].count; }
#     if (inv.items[7].count > 0) { s = s + inv.items[7].count; }
#     if (inv.items[8].count > 0) { s = s + inv.items[8].count; }
#     if (inv.items[9].count > 0) { s = s + inv.items[9].count; }
#     if (inv.items[10].count > 0) { s = s + inv.items[10].count; }
#     if (inv.items[11].count > 0) { s = s + inv.items[11].count; }
#     if (inv.items[12].count > 0) { s = s + inv.items[12].count; }
#     if (inv.items[13].count > 0) { s = s + inv.items[13].count; }
#     if (inv.items[14].count > 0) { s = s + inv.items[14].count; }
#     if (inv.items[15].count > 0) { s = s + inv.items[15].count; }

#     return s;
# }
# public function inv_slots(inv: Inventory): int {
#     const int n = 0;

#     if (inv.items[0].count > 0) { n = n + 1; }
#     if (inv.items[1].count > 0) { n = n + 1; }
#     if (inv.items[2].count > 0) { n = n + 1; }
#     if (inv.items[3].count > 0) { n = n + 1; }
#     if (inv.items[4].count > 0) { n = n + 1; }
#     if (inv.items[5].count > 0) { n = n + 1; }
#     if (inv.items[6].count > 0) { n = n + 1; }
#     if (inv.items[7].count > 0) { n = n + 1; }
#     if (inv.items[8].count > 0) { n = n + 1; }
#     if (inv.items[9].count > 0) { n = n + 1; }
#     if (inv.items[10].count > 0) { n = n + 1; }
#     if (inv.items[11].count > 0) { n = n + 1; }
#     if (inv.items[12].count > 0) { n = n + 1; }
#     if (inv.items[13].count > 0) { n = n + 1; }
#     if (inv.items[14].count > 0) { n = n + 1; }
#     if (inv.items[15].count > 0) { n = n + 1; }

#     return n;
# }

# public function make_line(t: string): TextLine {
#     const TextLine l = TextLine {
#         text: t,
#         length: 0,
#     };
#     return l;
# }
# public function make_doc(): TextDocument {
#     const TextLine l0 = make_line("Line 0");
#     const TextLine l1 = make_line("Line 1");
#     const TextLine l2 = make_line("Line 2");
#     const TextLine l3 = make_line("Line 3");
#     const TextLine l4 = make_line("Line 4");
#     const TextLine l5 = make_line("Line 5");
#     const TextLine l6 = make_line("Line 6");
#     const TextLine l7 = make_line("Line 7");
#     const TextLine l8 = make_line("Line 8");
#     const TextLine l9 = make_line("Line 9");
#     const TextLine l10 = make_line("Line 10");
#     const TextLine l11 = make_line("Line 11");
#     const TextLine l12 = make_line("Line 12");
#     const TextLine l13 = make_line("Line 13");
#     const TextLine l14 = make_line("Line 14");
#     const TextLine l15 = make_line("Line 15");

#     const array<TextLine,16> arr = {
#         l0,l1,l2,l3,
#         l4,l5,l6,l7,
#         l8,l9,l10,l11,
#         l12,l13,l14,l15
#     };

#     const TextDocument doc = TextDocument {
#         lines: arr,
#         count: 16,
#     };

#     return doc;
# }

# public function make_scores(): array<Score, 8> {
#     const Score s0 = Score { name: "A", value: 10 };
#     const Score s1 = Score { name: "B", value: 25 };
#     const Score s2 = Score { name: "C", value: 15 };
#     const Score s3 = Score { name: "D", value: 5 };
#     const Score s4 = Score { name: "E", value: 40 };
#     const Score s5 = Score { name: "F", value: 20 };
#     const Score s6 = Score { name: "G", value: 50 };
#     const Score s7 = Score { name: "H", value: 12 };

#     const array<Score, 8> arr = { s0,s1,s2,s3,s4,s5,s6,s7 };
#     return arr;
# }
# public function stats_of_scores(): Stats {
#     const array<Score,8> s = make_scores();
#     const int v0 = s[0].value;
#     const int v1 = s[1].value;
#     const int v2 = s[2].value;
#     const int v3 = s[3].value;
#     const int v4 = s[4].value;
#     const int v5 = s[5].value;
#     const int v6 = s[6].value;
#     const int v7 = s[7].value;

#     const int total = v0 + v1 + v2 + v3 + v4 + v5 + v6 + v7;

#     const int min1 = v0;
#     if (v1 < min1) { min1 = v1; }
#     if (v2 < min1) { min1 = v2; }
#     if (v3 < min1) { min1 = v3; }
#     if (v4 < min1) { min1 = v4; }
#     if (v5 < min1) { min1 = v5; }
#     if (v6 < min1) { min1 = v6; }
#     if (v7 < min1) { min1 = v7; }

#     const int max1 = v0;
#     if (v1 > max1) { max1 = v1; }
#     if (v2 > max1) { max1 = v2; }
#     if (v3 > max1) { max1 = v3; }
#     if (v4 > max1) { max1 = v4; }
#     if (v5 > max1) { max1 = v5; }
#     if (v6 > max1) { max1 = v6; }
#     if (v7 > max1) { max1 = v7; }

#     const int count = 8;
#     const int avg = total / count;

#     const string grade = "Fail";
#     if (avg >= 20) {
#         grade = "Pass";
#     }
#     if (avg >= 30) {
#         grade = "Good";
#     }
#     if (avg >= 40) {
#         grade = "Excellent";
#     }

#     const Stats st = Stats {
#         min: min1,
#         max: max1,
#         sum: total,
#         avg: avg,
#         grade: grade,
#     };

#     return st;
# }

# public function make_person(age: int, name: string, height: int, mood: string, day: string): Person {
#     const Person p = Person {
#         age: age,
#         name: name,
#         height_cm: height,
#         mood: mood,
#         day: day,
#     };
#     return p;
# }
# public function set_mood(p: Person, m: string): Person {
#     p.mood = m;
#     return p;
# }
# public function set_day_str(p: Person, d: string): Person {
#     p.day = d;
#     return p;
# }

# public function main(): int {
#     printf("Fog big file start\n");

#     const Person p0 = make_person(18, "Alice", 170, "Neutral", "Monday");
#     const Person p1 = make_person(25, "Bob", 182, "Happy", "Friday");
#     const Person p2 = make_person(31, "Charlie", 165, "Sad", "Wednesday");

#     p0 = set_mood(p0, "Happy");
#     p1 = set_mood(p1, "Sad");
#     p2 = set_day_str(p2, "Sunday");

#     printf("P0 mood: %s\n", p0.mood);
#     printf("P1 mood: %s\n", p1.mood);
#     printf("P2 day: %s\n", p2.day);

#     const Inventory inv = fill_inventory();
#     const int total_items = inv_count(inv);
#     const int used = inv_slots(inv);

#     printf("Inventory total count: %i\n", total_items);
#     printf("Inventory used slots: %i\n", used);

#     const TextDocument doc = make_doc();
#     printf("Doc first line: %s\n", doc.lines[0].text);

#     const Stats st = stats_of_scores();
#     printf("Stats sum: %i\n", st.sum);
#     printf("Stats avg: %i\n", st.avg);
#     printf("Stats grade: %s\n", st.grade);

#     const Vec2 va = make_vec2(10, 20);
#     const Vec2 vb = make_vec2(3, 7);
#     const Vec2 vc = add_vec2(va, vb);

#     const int d = dist2(vc);
#     printf("Vec2 dist2: %i\n", d);

#     printf("Fog big file end\n");
#     return 0;
# }

public function main(): int {
    return 0;
}