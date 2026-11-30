# Measuring what is found

Whether a change to the notes, the glossaries or `jotjam` itself finds more is measured, not believed: keep the
questions people and agents really ask, each with the note that answers it, in a file (a `_eval/` folder of the
shelf is never read as notes), and run `jotjam eval <file>`:

```
# org-a/_eval/questions.txt
late orders priced wrong => BUG-12
ตัดรอบกี่โมง => order cutoff, orders api
how is the shipping fee computed => -
```

A question passes when a note it names is among the first 5 of `jotjam find` and `jotjam context` shows it within the
budget without calling the answer weak; `question => -` is a question the library should say it does not answer
(nothing found, or a weak coverage). Each line prints `ok` or `FAIL`, the note's rank and why it failed; the last
line counts them. `--in` and `--budget` as for `jotjam context`; `--json` for a program. Its questions are never logged
as gaps. `jotjam dict --gaps` is where new questions for the file come from.
