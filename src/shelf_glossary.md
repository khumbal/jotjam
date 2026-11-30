---
title: {name} glossary
tags: [glossary]
as_of: {today}
---

The organisation's vocabulary: words that mean the same, one meaning a line, joined by an equals sign, and after
` : ` what they mean; `!=` keeps two words apart. It holds on the whole shelf; a project's or a team's own words go
in a `glossary.md` in its folder. `jotjam terms --in {name}` lists them, `jotjam dict --gaps` what searches lacked. Grow
it with `jotjam add {name}:glossary --source …`, one line a meaning:

```
- ราคา = price = pricing
- BOM = bill of materials : รายการวัตถุดิบที่ใช้ผลิตสินค้าหนึ่งชิ้น
- ราคา != rate
```
