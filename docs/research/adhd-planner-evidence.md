# Evidence for planner mode

Every rule in `coach plan` planner mode must trace to a row here. Each row says how strong the
evidence is and for whom. Where the evidence is weak or only indirect, the row says so and the
rule is marked a design choice. Nothing here is medical advice; coach is a task tool.

## How this was checked (2026-12-18)

The first draft came from search summaries. This pass re-checked every row against the source's
**abstract**, read through PubMed, Crossref, OpenAlex, ERIC and the publisher page where it loaded.
The publishers' own pages (APA PsycNet, JAMA, SAGE, Guilford) refused automated fetches (HTTP 403),
so **no full text was read** except where a row says otherwise. A figure that is not in the abstract
is marked **not verified** and is not relied on. Where the old draft was wrong, the row says what
changed.

## Evidence table

| # | Design rule | Evidence | Strength and limits |
|---|---|---|---|
| 1 | Turn each chosen task into an if-then plan ("If it is 9:00 and I have coffee, then I open the invoice file") | [Gollwitzer & Sheeran 2006](https://doi.org/10.1016/S0065-2601(06)38002-1) (meta-analysis, general population): 94 independent tests, d = .65 on goal attainment (abstract). The earlier "8,461 people" is **not verified** (not in the abstract; the open PDF has no text layer). [Gawrilow & Gollwitzer 2008](https://doi.org/10.1007/s10608-007-9150-1): two studies in **children** with ADHD; if-then plans raised Go/No-Go inhibition to the level of children without ADHD (study 1), and plans plus stimulant medication gave the best result (study 2). [Gawrilow, Gollwitzer & Oettingen 2011](https://doi.org/10.1521/jscp.2011.30.6.616): two studies in **children** with ADHD; fewer perseverative errors on a shifting task, and better maths problem solving that needed working memory and distraction control | Strong in general. In ADHD the evidence is **children on lab tasks only**; none of it is adults or real chores (see row 7). Self-made plans may work less well than supplied ones, so coach proposes a plan and the user edits it |
| 2 | Teach planning and organising skills: a calendar and task list, problem solving, splitting tasks into steps | [Safren et al. 2010, JAMA](https://pubmed.ncbi.nlm.nih.gov/20736471/): RCT, 86 adults already on ADHD medication with persistent symptoms; 12 individual sessions of CBT vs relaxation with educational support; responders 53% vs 23% (clinician global impression) and 67% vs 33% (ADHD rating scale); responders kept gains at 6 and 12 months (abstract). [Solanto et al. 2010](https://pubmed.ncbi.nlm.nih.gov/20231319/): RCT, 88 adults, 12-week group therapy built on time management, organisation and planning vs supportive therapy; odds ratio 5.41 for response (95% CI 1.77 to 16.55). [Van der Oord et al. 2020](https://pubmed.ncbi.nlm.nih.gov/29998770/): RCT, 58 college students, six-session planning intervention; one modest effect (inattention); other gains appeared in both groups | Moderate for adults: two RCTs, both of a whole therapy package delivered by a clinician, and neither isolates "splitting tasks into steps". The student trial is mixed. That Safren's programme includes an organising and planning module is **not verified** from the abstract |
| 3 | Interview and coach the user through the task, rather than only sorting it | [Field et al. 2013](https://eric.ed.gov/?id=EJ1026813), *Journal of Postsecondary Education and Disability* (not the SAGE link the first draft gave, which was Prevatt & Yelland): students with ADHD randomised to weekly phone coaching or a comparison group; coaching group scored higher on a learning-strategies inventory (LASSI) and a well-being scale. The sample size "127" is **not verified** (not in the abstract). [Prevatt & Yelland 2015](https://pubmed.ncbi.nlm.nih.gov/23509112/), *Journal of Attention Disorders*: 148 college students over 5 years, 8-week coaching by novice coaches, improvement on all 10 study-skill areas; **not randomised**, the authors call for an RCT. The earlier "biggest gains in time management and concentration" is **not verified** and was removed | Weak to moderate. Outcomes are mostly self-report scales; college students; human coaches, not software. coach cannot claim an AI interview is as effective |
| 4 | Keep today's chosen list short and warn above 3 | [Cowan 2001](https://doi.org/10.1017/S0140525X01003922) (the paper's title puts short-term memory capacity at about 4; the first draft linked an unrelated 2024 paper; capacity limits are still debated; abstract not read here). [Kasper et al. 2012](https://pubmed.ncbi.nlm.nih.gov/22917740/): meta-analysis in **children** with ADHD, large working-memory deficits. The earlier "d about 0.7" is **not verified** (the abstract says "large"). [Alderson et al. 2013](https://pubmed.ncbi.nlm.nih.gov/23688211/): meta-analysis, 38 studies in **adults** with ADHD, moderate-size deficits that persist | The number 3 is a design choice (it matches coach's `focus_count` default), not a finding. The research supports "working memory is limited", and nothing here tests whether a shorter list helps. The warning must say that and let the user go ahead |
| 5 | Make the first step tiny and immediate; avoid long waits before any payoff | [Sonuga-Barke 2003](https://pubmed.ncbi.nlm.nih.gov/14624804/): a theory that delay aversion and executive dysfunction are two separate routes to ADHD. [Sjöwall et al. 2013](https://pubmed.ncbi.nlm.nih.gov/23061803/) (the first draft linked this paper as Sonuga-Barke): 102 children with ADHD vs matched controls differed on every measure **except delay aversion** | Theory with mixed support, children only. The earlier "14% impaired" figure is **not verified**. This is a design choice, not a finding; no study of first-step size in adults was found (row 8) |
| 6 | Time estimates: ask for them and compare with actual minutes later | [Noreika, Falter & Rubia 2013](https://pubmed.ncbi.nlm.nih.gov/23022430/): review; people with ADHD are consistently impaired in motor timing, perceptual timing and temporal foresight, most clearly in synchronisation, duration discrimination, reproduction and delay discounting. (Replaces the Barkley web page the first draft cited; Barkley's 1997 abstract does not mention time) | Review of lab timing tasks. It does not show that people with ADHD misjudge how long a chore takes. coach already stores estimate and actual minutes, so it can show the user their own pattern instead of asserting one |
| 7 | If-then plans for **adults** in daily life | **No study found.** Searched PubMed with "implementation intention" or "if-then" with ADHD and adults, college students and prospective memory (2026-12-18). Nearest: [Altgassen et al. 2026](https://pubmed.ncbi.nlm.nih.gov/41684048/): adults with ADHD (32 and 31 in two conditions) and controls kept a diary of everyday intentions; imagining the action while forming the intention (episodic future thinking, not an if-then plan) raised the number carried out, but not significantly once verbal ability was controlled | Weak and indirect. Absence from this search is not proof that no study exists. Planner mode may offer if-then plans, but must not claim they are shown to work for adults with ADHD |
| 8 | Break a task into small steps; size of the first step | **No ADHD study found** that tests task breakdown or first-step size in adults, or children. Searched PubMed with "task breakdown", "task initiation", "first step", "subgoal" and "short-term goals" (2026-12-18). Only indirect support: the skills-package trials in row 2 teach planning, without testing step size | None directly. Step-splitting is a design choice supported only by the package trials in row 2 |

## What we will not claim

- That planner mode treats or improves ADHD. The evidence is for specific techniques, mostly in lab
  settings or human-delivered programmes.
- That 3 is the right number for everyone, or that if-then plans are proven for adults with ADHD in
  daily life. Row 7 found no such study.
- That tiny first steps or task breakdown are proven for ADHD. Row 8 found no such study.
- Anything about body doubling, "dopamine menus", time blindness as a diagnosis, or similar popular
  ideas. No source reviewed here covers them. They stay out until a source is added.

## Open gaps

1. Full texts were not read. Numbers marked **not verified** need the paper itself (library access
   or the authors' open copies).
2. Decide with the owner how the interview wording is reviewed (a clinician or researcher, if any).
