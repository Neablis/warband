# Working a review

- **A finding is a claim, not an order.** Check it against the code. Fix it, or answer why not.
- **Mitchell's comments** are different: do what they ask, or ask one question. Never argue by silence.
- A fix names its commit. A finding answered without a change gets the reason in one or two sentences.
- A finding that is right but belongs elsewhere becomes a known issue, linked.
- Two reviewers disagreeing, or a finding that would change the design, goes to Mitchell.

**What we post to GitHub is short.** A review is a verdict line and one line per blocking finding. A
reply is one line naming the commit. A CI fix is one line. The full review stays in a local file for
whoever fixes it.
