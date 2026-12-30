# Plans

A plan is the set of decisions a builder cannot make alone. It lives here while its milestone is open
and is deleted when the milestone closes; anything lasting moves to an ADR or a known issue first.

Every plan has: the milestone and spec section; the order of parts and why; then per part its theme,
its files with entry points and test files, the interfaces later parts rely on, the tests that go red
first with their exact values, and what can be seen or played at the end. It names no function bodies
unless the tests leave the algorithm open.
