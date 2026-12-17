# 5. Behavior semantics

## Overview

Ch. 3 introduced behaviors, activations and claims; ch. 4 fixed what
arrives at the layer boundary and when. This chapter says how a program
reacts: how an activation waits for events and time, and, above all,
what happens when several activations are undecided at once. A
tap-hold key, a combo and a tap dance all defer events while they
decide; this chapter gives the one set of rules by which they compose
(Principle 1.6). Tap-hold, combos and the rest are not mentioned in the
rules: they are behaviors written on top of them (ch. 9).

The whole model fits in a few sentences:

- **One queue.** The running activations form a queue, in the order they
  started. Resident behaviors start first, so they are at the front.
- **Events walk down the queue.** Each event is offered to the
  activations from front to back. An activation that is not waiting for
  it lets it pass. One that is waiting for it reacts, and then either
  **takes** it (no one behind sees it), **defers it** (it waits
  there), or lets it pass on. A press that reaches the end of the queue
  starts a new activation through the keymap.
- **Deferred events resume where they stopped.** When an activation stops
  deferring, its deferred events continue from just behind it, in their
  original order and with their original timestamps, so whatever starts
  from them sees the outcome of the decision that deferred them.
- **Time is measured from when things happened; outputs happen now.**
  Durations are measured from the original timestamps, even when events
  are replayed later. Claims, and so reports, are made at the time of the
  step that makes them, never in the past.
- **Everything is bounded.** Deferred events have a declared capacity, and a
  behavior that would exceed it is told so and must decide. There is at
  most one activation per input source. Every behavior is a finite-state
  machine.

Inside one activation, a behavior is sequential code that awaits events
and timeouts. It can **become** another behavior, which takes over as if
it had been chosen at the key's press, and it can **tap** another
behavior. It cannot run two behaviors side by side.

Two additions serve features that watch what is being output rather than
which key was pressed, such as key overrides and Caps Word:
**output mappings**, pure declarations that rewrite the claims before
reports are computed, and **claim-change events**, which tell waiting
activations that a claim began or ended.

The first picture shows how the main terms relate. A behavior is code,
as a function is; an activation is one running instance of it, as a
call is. Solid arrows are what a program does on every key press;
dotted arrows are the two additions above and host events.

```mermaid
flowchart LR
  src["Input source<br/>(key, encoder step, …)"]
  ev["Input event<br/>(press / release)"]
  km["Keymap"]
  beh["Behavior<br/>(code)"]
  act["Activation<br/>(a running behavior)"]
  st[("Shared state")]
  cl["Current claims<br/>(ordered list)"]
  oi["Output item<br/>(host key, modifier,<br/>consumer control)"]
  ki["Key intent<br/>(optional host key,<br/>modifiers added / suppressed)"]
  map["Output mappings"]
  rep["Reports"]
  host["Host"]

  src -- "produces" --> ev
  ev -- "walks the activation queue;<br/>waiting activations react" --> act
  ev -- "a press that reaches<br/>the end of the queue" --> km
  km -- "chooses, for the press's<br/>input source" --> beh
  beh -- "starts as a new activation,<br/>appended to the queue" --> act
  act -- "become Y / tap Y:<br/>runs Y in the same activation" --> beh
  act -- "begins / ends claims" --> cl
  act -- "reads / writes" --> st
  cl -- "each claim names one" --> oi
  cl -- "or one" --> ki
  ki -- "is resolved into" --> oi
  cl --> map
  st -. "read by" .-> map
  map -. "mapped claims" .-> rep
  cl -- "(no mapping declared)" --> rep
  oi -- "sets of them make up" --> rep
  rep --> host
  cl -. "claim-change events<br/>began(x) / ended(x)" .-> act
  host -. "host events" .-> act
```

The second picture follows one input event down the queue. Here `K0`
is a tap-hold key that has not decided yet, so it defers what reaches it;
the press of `K2` stops there and is replayed later, from just behind
`K0`, once `K0` decides.

```text
 input event: press K2 (t = 120 ms)
      │
      ▼
 ┌────────────────┐     ┌─────────────────────┐     ┌─────────────────┐
 │ resident       │     │ activation of K0    │     │ activation of K1│
 │ (no own key)   │────▶│ tap_or_hold, in a   │ ─ ─▶│                 │─ ─▶ end of queue
 │ not waiting    │pass │ deferring wait      │     │                 │      │
 │ for this       │     │ deferred: [press K2]│     │                 │      ▼
 └────────────────┘     └─────────────────────┘     └─────────────────┘  keymap: K2 → behavior
                                  ▲                                       → new activation
   front of queue                 │                      back of queue      appended at the back
   (started first)         stops here for now
```

At each activation the event meets, one of four things happens:

```text
                     ┌─ not waiting for it ─────────────▶ passes on unchanged
 event reaches  ─────┤
 an activation       └─ waiting for it ─▶ reacts, then ─┬▶ takes it (presses only): no one behind sees it
                                                         ├▶ defers it (deferring wait): it stays here
                                                         └▶ passes it on
```

## Concepts

Terms from ch. 3 and ch. 4 (activation, claim, input event, semantic
time, …) are used as defined there.

*Waiting and reacting*

- **Wait** — the state of an activation whose code is suspended at an
  `await`. A wait lists what the activation is waiting for: kinds of
  events (a press or release of its own input source, of a given one, or
  of any other; a host event; a claim-change event) and at most one
  timeout. The activation's **own input source** (`self`) is the one
  whose press started it; a resident activation has none.
- **Reaction** — running an activation's code from the moment a wait
  ends until the next wait, or until the activation finishes. A reaction
  takes no time: everything it does happens at one instant.
- **Take** — what an activation does to a press it reacted to when that
  press must not reach anyone behind it.
- **Deferring** — a wait can be a **deferring wait**. While an activation
  is in a deferring wait, every event that reaches it stays with it
  (**deferred events**) instead of going on. When it stops deferring, it
  **lets them through**.
- **Pending** — an activation is pending while it defers events. This is
  the "undecided" of Principle 1.6: undecided activations that defer
  nothing do not affect anyone else.
- **Committed** — a claim change is committed as soon as it is made;
  it is never undone. Changing one's mind means making further claim
  changes, never retracting earlier ones (design doc §4.4).

*The queue and its steps*

- **Activation queue** — the running activations, in the order they
  started. An activation is **ahead of** those that started after it and
  **behind** those that started before it.
- **Item** — what one step processes: an input event from the layer
  boundary, or a timer expiring.
- **Step** — the processing of one item, including every reaction it
  causes, until every activation is waiting or has finished. The
  **step time** is the item's timestamp.
- **Timer** — the timeout of a wait, with its **deadline**: the point
  in semantic time at which it expires.
- **Event time** — the timestamp of the event an activation is reacting
  to (for a timer, its deadline). During replay (below) it can be
  earlier than the step time.
- **Replay** — delivering deferred events after they were deferred, with their
  original timestamps, within a later step.

*Changing behavior*

- **Become** — an activation's current behavior ends and another behavior
  continues the activation, as if it had received the activation's most
  recent press itself.
- **Tap** (a behavior) — giving a behavior a press and a release of the
  activation's own input source at one instant, as a step of an encoder
  is (Rule 3.9).
- **Finish** — an activation finishes when its code ends; it then leaves
  the queue.

*Bounds and outputs*

- **Deferral capacity** — the largest number of events all
  activations together may defer at once, declared by the program.
- **`full`** — what an activation receives, instead of deferring one more
  event, when the deferral capacity is reached.
- **Claim-change event** — `began(x)` or `ended(x)`: an event saying that
  a claim of the output item or key intent *x* began or ended. It is not
  an input event: it arises inside the behavior layer.
- **Output mapping** — a declaration that rewrites the list of current
  claims, as a pure function of that list and of shared state, before
  reports are computed from it (Rule 3.14).

## How to read the rules

The rules describe a run as a sequence of small steps, each turning one
complete snapshot of the program into the next one. This style is called
*small-step operational semantics*; it matches the state machines that
behaviors compile to (Principle 1.11). A snapshot, or **configuration**,
contains:

- the activation queue, and for each activation where its code is
  suspended (its control state), its local data, and its deferred events;
- the values of shared state and of host state (Rule 4.24), and the list
  of current claims;
- the timers that are set;
- the claim-change events collected and not yet delivered (Rule 5.15);
- the input events not yet processed.

Reading a rule means asking: *given a configuration like this, what is
the next one?* Rule 5.4 picks the next item; Rules 5.5–5.11 say what
delivering an event, deferring, replaying and becoming do to the
configuration; Rules 5.12–5.16 cover finishing, bounds and outputs;
Rules 5.17 and 5.18 cover what every behavior must satisfy and how a run
begins and ends. The
rules are written as numbered procedures rather than inference rules: a
procedure step "deliver *e* to the next activation" is a transition from
one configuration to the next, and the order of the procedure steps is
the order of the transitions. Nothing happens between two transitions,
and nothing happens in parallel: every result is determined (Principle
1.9).

## Rules

### Rule 5.1: Behaviors react in instants

A behavior's code runs only in reactions. A reaction starts when a wait
of its activation ends, or when the activation starts, and runs until
the code reaches its next wait or its end. A reaction takes no semantic
time: every claim change and every write of shared state it makes
carries the step time (Rule 5.4). A reaction ends after a bounded amount
of work (Rule 5.17).

*Reading:* code between two `await`s runs all at once. Time passes only
while an activation waits.

*Consequences:* there is no "busy" behavior that delays others. Whether
a reaction is fast or slow on real hardware changes latency only, within
the layer-boundary contract (ch. 4).

### Rule 5.2: The activation queue

The running activations form one queue, ordered by when they started.
Resident activations start at the start of a run (Rule 3.10), so they are
at the front, in the order they started. An activation started by a press
(Rule 5.5) joins the queue at the back. An activation leaves the queue
when it finishes (Rule 5.12); becoming another behavior (Rule 5.10) does
not change its place.

*Consequences:* "who sees an event first" is answered by when each
activation started, which depends only on the input and the program. No
feature has a fixed place: a combo sees a press before a tap-hold only
because the keymap made the combo the behavior that the first key's
press starts (Examples).

### Rule 5.3: Waits

An `await` lists the events and the timeout the activation waits for;
each entry is an **outcome**, and may have a condition (a guard). The
wait ends with the first outcome that occurs, according to the order in
which the items and events are processed (Rules 5.4, 5.5). An event that
matches no outcome, or matches only outcomes whose condition is false,
is an event the activation is not waiting for, and does not end the
wait. A guard is evaluated when the event is offered to the activation
(Rule 5.5), with the shared state as it is then; it may read shared
state and must perform no other effect (checked statically, also
through the functions it calls). A timeout `after(d)` set when the wait begins has the deadline
*event time* + *d* (Rule 5.9); it is the activation's only timer, and it
is discarded when the wait ends in any way, or when the activation
becomes another behavior or finishes. A wait may be a deferring wait
(Rule 5.6).

The events a wait can list are: a press or release of the activation's
own input source, of a given input source, or of any input source other
than its own (for a resident activation, which has no input source of
its own, any input source); a release whose press this activation has
deferred; host events
(Rule 3.5); claim-change events (Rule 5.15); and `full`, for a deferring
wait (Rule 5.13).

*Reading:* `await` is like waiting on several futures and taking the first
to complete. Which completes first is fixed by the order of events, not
by scheduling.

*Consequences:* a tap-hold decision is written as one `await` over the
key's release and a timeout. A behavior waiting only for its own release
lets every other key's events pass untouched.

### Rule 5.4: Steps and their order

A run is a sequence of steps. At the start of a run the resident
activations start, at timestamp 0, before any step (Rule 3.10). Each
step processes one item: the next input event from the layer boundary,
or the expiry of a timer that is due (Rule 5.8). The next item is the
one with the earliest timestamp, and among items with the same
timestamp:

1. input events come before timers, in the order the layer-boundary
   contract gives them (Rule 4.14);
2. timers are ordered by the queue position of their activations, front
   first (an activation has at most one timer, Rule 5.3).

The step time is the item's timestamp. An input event is delivered to
the queue (Rule 5.5); a timer ends the wait it belongs to, and the
activation reacts. Claim-change events are delivered as Rule 5.15 says.
The next step begins only when every activation is waiting or has
finished.

A timer that is not due (Rule 5.8) is not processed at its deadline: it
expires in the later step that makes it due. For the purposes of Rules
4.13, 4.21 and 4.25, it counts as processed in that step, not at its
deadline.

*Reading:* events and timeouts are handled strictly in time order. When
an event and a timeout fall at exactly the same time, the event wins: a
key released exactly when a timeout expires counts as released before
it. Each event is dealt with completely before the next.

*Consequences:* "within *d*" is inclusive everywhere: a key released at
exactly the end of a tap-hold term is a tap, and a second key pressed at
exactly the end of a combo's window joins the combo (TV 5.3, TV 5.10).
Semantic time has microsecond resolution (Rule 3.2), so exact ties are
rare in practice, but they have one defined result.

### Rule 5.5: Delivering an event along the queue

To deliver an event *e* starting at a position in the queue (the front,
for a new input event), for each activation *A* from that position to the
back, in order:

1. If *A* is waiting for *e*, *A* reacts to it. If *A* took *e*,
   delivery stops.
2. If *A* is now in a deferring wait (Rule 5.6), whether it was already or
   has just reached one, *e* joins *A*'s deferred events, and delivery stops,
   unless the deferral capacity is reached (Rule 5.13).
3. Otherwise *e* passes *A*. If *A* stopped deferring in its reaction, its
   deferred events have been let through first (Rule 5.7), and *e* follows
   them; if *A* became another behavior, Rule 5.10 says how that behavior
   receives *e*.

A claim-change event is never deferred: in step 2 it passes *A* instead
(Rule 5.15).

If *e* passes the last activation and is a press, the keymap is applied
(Rule 3.9), the resulting behavior is started as a new activation at the
back of the queue, and that activation reacts to the press as its first
event. Any other event that passes the last activation has no further
effect.

Only a press can be taken. A release or a host event can be deferred
but never taken.

The release that matches a press reaches the activation that received the
press (Rule 3.9): that activation is ahead of everything started after the
press, so the release reaches it unless an activation ahead of it defers
the release, in which case the release reaches it when it is let through.
It then passes on to activations behind, like any event.

*Reading:* an event goes from the oldest activation to the newest. Each
activation that is waiting for it gets a say; one that is deferring events
keeps it for later. A press nobody took becomes a new activation.

*Consequences:* a second tap of a tap dance is a press that reaches the
tap dance's own activation first, which takes it, so no new activation
starts (TV 5.14). A resident activation can take presses, for example to
lock the keyboard (TV 5.19). A release can be delayed but is never lost,
so an activation can always end what its press began. Activations behind
the owner of a key may also react to that key's release, for example to
undo an override when an earlier modifier key is let go.

### Rule 5.6: Deferring

While an activation is in a deferring wait, it defers every event that
reaches it (Rule 5.5): both the events it is waiting for, after reacting
to them, and those it is not. It keeps deferring through reactions that
lead to another deferring wait. It stops deferring, and lets its deferred events
through (Rule 5.7), when its code reaches a wait that is not deferring,
finishes (Rule 5.12), or becomes or taps another behavior (Rule
5.10).

A resident activation cannot use a deferring wait (checked statically,
in the resident's behavior and every behavior it can reach by `become`):
it has no key whose release would end its deferring, and Rule 3.10
forbids it to keep a release from the activation that received the
press.

*Reading:* deferring is a property of a wait. `match await deferring { … }`
says: "until I decide, keep everything that comes my way".

*Consequences:* events behind a pending activation keep their order. A
tap-hold that must see whether another key is pressed *and released*
before deciding defers both events, and its decision comes before either
reaches the other key's activation (TV 5.6). A behavior that never
defers never delays anyone.

### Rule 5.7: Letting deferred events through

When an activation *A* stops deferring, its deferred events are delivered, in
the order they were deferred, starting from the position just behind *A*
(Rule 5.5), each with its original timestamp, and before anything else
in the current step. If *A* is becoming another behavior, they are first
delivered to that behavior (Rule 5.10). Timers that become due while
they are replayed fire among them (Rule 5.8). A deferred event may be deferred
again by an activation further back; it then stays there. From the moment
*A* lets them through, they no longer count as deferred (Rule 5.13) until an
activation defers them again.

*Reading:* the deferred events continue exactly where they stopped, as if
they had just arrived, with their original times. Activations ahead of
*A* do not see them again: they saw them already.

*Consequences:* a press that was deferred starts its activation after the
decision that deferred it: the keymap is applied to the shared state as the
decision left it, so a key pressed during a layer-tap's undecided time
is looked up in the layer the layer-tap chose (TV 5.8). How long the
deferring activation took to decide changes when outputs appear, never
which outputs appear.

### Rule 5.8: Timers behind a pending activation

A timer of activation *X* with deadline *d* is **due** when the step time
has reached *d* and no activation ahead of *X* defers an event with a
timestamp at or before *d*. A timer that is not due does not expire, even
if *d* has passed.

When deferred events are replayed (Rule 5.7), or an activation becomes
or taps another behavior (Rule 5.10), in a step with step time
*T*, every timer that is due and has a deadline before *T*, including
timers set during that hand-over, fires during it: before the first
replayed event whose timestamp is later than its deadline, or at the end
of the hand-over if there is no such event (or no event is replayed). Timers that fire at
the same point are ordered as in Rule 5.4. A timer whose deadline is *T*
or later is an ordinary item (Rule 5.4).

*Reading:* an activation stuck behind a pending one does not see time
move past events it has not received yet. When those events arrive, it
catches up in the right order: events and timeouts are interleaved as
they would have been had nothing been deferred.

*Consequences:* the decisions of the activations behind a pending one do
not depend on how long it took to decide (TV 5.7). A replayed tap-hold
whose term ended during the wait becomes a hold during the replay,
because the finger really was down for longer than the term. This does
not conflict with the delivery bound of Rule 4.13: the contract bounds
when input events reach the behavior layer, and a pending activation
that defers them is part of the program's meaning. A pending activation
without a timeout can keep the timers behind it waiting for as long as
its key is held; ch. 7 warns about deferring without a timeout (Rule
7.20).

### Rule 5.9: Event time and step time

When an activation reacts to an event, the event time is that event's
timestamp; when it reacts to a timer, the event time is the timer's
deadline; when it reacts to `full`, it is the timestamp of the event
that would have been deferred; when it starts at the start of a run, it is
0. A timeout set by
a wait counts from the event time of the reaction that reached the wait.
Claim changes, the report changes they cause (Rule 3.15) and writes of
shared state carry the step time.

*Reading:* a behavior measures durations from when things happened. It
acts at the current time, because the past cannot be changed.

*Consequences:* outside replay the two times are equal. During a replay
they differ: a replayed press still starts its timeout from the moment
the finger went down (ch. 4), while what the replayed activation outputs
appears now, after the outputs of the decision that deferred it.

### Rule 5.10: Becoming another behavior

When an activation *A*'s code executes `become` *Y*:

1. *A*'s remaining claims end, as one claim change (Rule 3.13).
2. *Y* takes over *A*, keeping its place in the queue. *Y* receives
   *A*'s most recent press of its own input source, with its original
   timestamp, as its first event. A resident activation has no such
   press; *Y* then starts with the event time of the current reaction.
3. *Y* then receives, one at a time, in order and with their original
   timestamps, the events *A* has deferred and then the event *A* was reacting
   to, if any, unless *A* took it or it is that press. Each of them is
   handled at *A*'s position as in Rule 5.5 (so if *Y* lets it pass, it
   continues behind *A* before *Y* receives the next one), and *Y*'s
   timer fires among them as in Rule 5.8.

`become tap` *Y* **taps** *Y*: it is a become with one difference.
Instead of the most recent press, *Y* first receives a press and then a
release of *A*'s own input source, both at the event time of the
current reaction, with nothing in between (as for an encoder step, Rule
3.9). The event *A* was reacting to is not given to *Y* if it is the
release of *A*'s own input source, which the made-up release stands
for. A resident activation, having no input source of its own, cannot
use it.

`become` and `become tap` end *A*'s current behavior: no code of it
runs afterwards.

*Reading:* becoming *Y* means "*Y* should have been this key's behavior
all along": *Y* is started as if the key had just been pressed, and is
shown everything the activation has not passed on yet, at the original
times. It acts now. Tapping *Y* means pressing and releasing its key at
once, now: a tapped tap-hold sees an immediate release and so taps; a
tapped one-shot behavior starts waiting for the next key.

*Consequences:* a combo that is not completed becomes the key's own
behavior, and that behavior measures its term from the finger going down,
not from when the combo gave up, so putting a key in a combo does not
change its tap-hold timing (TV 5.11). Nested tap-holds measure every term
from the same press (TV 5.12). For a tap dance, the most recent press is
the latest tap, so a hold after two taps starts from the second press.
`become` is how an undecided behavior is "canceled": it is replaced, and
the events it deferred are handed to its replacement. Any behavior can
be the tap of a tap-hold (Principle 1.2), and what that means follows
from the behavior itself; nothing is special-cased. For an output item,
`become tap A` outputs what `tap A` outputs, since `A` as a behavior
claims `A` until its key's release (Rule 3.7), but it ends the code.

### Rule 5.11: Tapping

`tap` *x*, where *x* has the type of an output item or key intent, is
the tap of Rule 3.15. It may appear anywhere in a behavior's code, and
the code goes on after it. An operand of type `Behavior` is a type
error, even one bound to an output item, since its type is checked
(Rule 7.1), not its value: a behavior is tapped by `become tap` (Rule
5.10), which ends the code.

*Reading:* `tap` outputs an item and releases it at once; handing the
key to a behavior as if it were pressed and released is `become tap`.

*Consequences:* whether the code goes on after a statement shows in its
first word: only `become`, with or without `tap`, ends it (Rule 5.17;
TV 5.34). A tapped output item is simply output and released.

### Rule 5.12: Finishing

When an activation's code ends, the activation finishes: its remaining
claims end as one claim change (Rule 3.13), it lets its deferred events
through (Rule 5.7), and it leaves the queue. A release that reaches no
activation because the one that received the press has finished has no
effect (Rule 3.9).

*Consequences:* a finished activation leaves nothing claimed and nothing
deferred.

### Rule 5.13: Deferral capacity

A program has one deferral capacity *N*, a positive integer: the
largest number of events all activations together may defer. If the
program does not declare it, the standard library's default of 16
applies (Rule 9.4). A program declares it in `main` (Rule 10.11).

When an event *e* is about to join an activation *A*'s deferred events
(Rule 5.5, step 2) while *N* events are already deferred, *A* receives `full`
instead, as the outcome of its deferring wait, after any reaction it has
already had to *e*. *A*'s reaction to `full` must leave the deferring wait:
by reaching a wait that is not deferring, finishing, becoming another
behavior or tapping one. Its deferred events are then let through (Rule 5.7)
and *e* continues as in Rule 5.5, step 3; if *A* became a behavior *Y*
and had not reacted to *e*, *Y* receives *e* (Rule 5.10).

Every deferring wait must have a `full` outcome. The reaction to `full`
must not reach a deferring wait of the same behavior; if it becomes or taps
another behavior, that behavior may defer, but following `full` outcomes
from behavior to behavior must never lead back to one already passed.
These checks are made on the whole program, once the behaviors passed as
arguments are known (Rule 7.20).

*Reading:* when the shared space for deferred events is full, the activation
that would have to defer one more is told so, and must decide on the spot,
for example by taking the timeout branch early. If it hands over to
another undecided behavior (a combo giving up in favor of a tap-hold),
that one is told in turn when it fills up; the chain always ends. Nothing
is dropped, reordered or reset.

*Consequences:* memory for deferred events is fixed at compile time
(Principle 1.11), and overflow is an ordinary event with the outcome
the behavior's author wrote (TV 5.15). Standard-library policies
handle `full`, so declarative programs never mention it. Whether a given
capacity can be reached at all, given the debounce of each key, is
shown in the build report (Rule 7.24). Deferring without any timeout is
allowed; ch. 7 warns about it (Rule 7.20), because it can delay other
keys for as long as a key is held.

### Rule 5.14: At most one activation per input source

Consider an activation started by a press of input source *s*. Whenever
*s* is released as far as that activation knows (the release of the most
recent press of *s* it received has been delivered to it, not merely deferred
by it), each of its waits must include the next press of *s*, and its
reaction to that press must take it or finish. Once it has taken a press
of *s*, the obligation lapses until that press's release is delivered to it.
This is checked statically, through `become` (with or without `tap`), for every
behavior that the keymap can start; a behavior that only resident
activations run has no input source of its own, and no such
obligation.

*Reading:* a behavior that lingers after its key is released (a tap
dance waiting for a second tap, a one-shot key, a quick-tap window)
decides what a new press of its key means: it either continues with it
or steps aside.

*Consequences:* at any time there is at most one activation per input
source, plus the resident activations, so the number of activations is
known at compile time (Principle 1.11). Two overlapping runs of one key's
behavior cannot happen; a behavior that wants a second press to queue up
more work counts it in its own data, up to a bound it states.

### Rule 5.15: Claim-change events

Each claim change produces claim-change events: `began(x)` for the claim
it begins, or `ended(x)` for each claim it ends, where *x* is the claimed
output item or key intent. They carry the step time. They are collected
in the order of the claim changes. Whenever the delivery of one event
completes (an input event, a replayed event, or a claim-change event
itself), or a timer's reaction completes, the collected claim-change
events are delivered one by one from the front of the queue (Rule 5.5)
before anything else happens; claim changes made by the resident
activations at the start of a run are delivered once all of them have
started. A claim-change event is never deferred (Rule 5.5): a pending
activation reacts to it if it waits for it and otherwise lets it pass.

A reaction to a claim-change event must not begin a claim, also through
any behavior it becomes or taps. It may end claims and write shared
state. This is checked statically.

*Reading:* activations can watch what is being output, whichever
behavior outputs it. Watching cannot output anything new, so the chain
"claim, event, claim, …" stops after one round.

*Consequences:* Caps Word can end when a non-letter is typed, one-shot
modifiers can end at the next output whatever produced it, and a Repeat
Key can record the last key output (TV 5.24). Because they are delivered
right after the event that caused them, also during a replay, a deferred
"Space then H" gives the same output as one that is not deferred (TV 5.36). Since
they are never deferred, they do not use the deferral capacity, and an
activation behind a pending one may see one before older events that are
still deferred. Since reactions to these events never begin claims, each
claim change causes boundedly many further claim changes (only ends),
and every step terminates.

### Rule 5.16: Output mappings

A program may declare output mappings. An output mapping rewrites each
claim in the list of current claims (each an output item or key intent,
in the order the claims began): it is a pure function that, given one
claim, the modifiers of the keyboard report that Rule 3.14 derives from
the list it receives, and the values of shared state, gives either
nothing, which removes the claim, or one output item or key intent,
which replaces it (possibly the claim itself); its type is given in
Rule 7.19. A replacement that is the claim itself keeps the claim's
place. After each mapping is applied, the replacements it gave that
differ from their claims are moved to the end of the list, keeping
their order among themselves; the next mapping receives the list so
ordered. A mapping performs no effects and does not read host state. The program's output mappings are applied in declaration
order (across modules, in module order, Rule 10.13), and Rules 3.14 and
3.16 apply to the resulting list instead of the claims themselves; for
Rule 3.16, a claim change that begins a claim begins the item that
replaces it, if any, and a replacement that starts or changes without
its claim beginning begins nothing.

The reports are recomputed, and report changes output as in Rule 3.15,
after every claim change and after every write of a shared state
variable that an output mapping reads.

*Reading:* an output mapping says what should reach the host for a given
set of claims, at every moment. It is a relation, not a step in a
procedure: when Shift stops being claimed, an override that depended on
Shift stops applying on its own. A replacement counts as newer than
every claim, so the modifiers it adds or suppresses win over the claims
that made it apply.

*Consequences:* key overrides, US-on-JIS character fixes and swapping
Ctrl and Gui by an OS mode are output mappings (TV 5.25). A key
override works whichever of the modifier and the key is pressed first,
and however many modifier keys are held: pressing Shift while Backspace
is held gives Delete, not Shift + Delete (TVs 9.32, 9.37). The reports
remain a function of the claims, their order and shared state (Rule
3.14). The keymap,
indicator bindings and output mappings are the three declarations of the
behavior layer that are not behaviors (Principle 1.5). Since mappings are
pure and their inputs are finite, conflicts between them can be found
statically (Rules 7.20, 7.21). Rule 3.14 stays as it is for programs without output
mappings.

### Rule 5.17: Finite-state behaviors

A behavior must satisfy these restrictions, checked statically:

- every loop either passes through an `await` on every iteration or
  has a number of iterations bounded at compile time (for example, one
  per element of a set, Rule 7.16);
- a loop whose number of iterations is not bounded at compile time
  cannot go round with no time passing: on every path through its body
  back to its start that waits only for timeouts, the timeouts add up
  to more than zero. Every branch of an `if` or `match`, and every
  guarded timeout, is a possible path. A duration counts as zero unless
  it is compile-time evaluable at that use of the behavior (Rule 7.10),
  which follows an argument through the behaviors and functions that
  hand it on;
- a behavior does not call itself or another behavior except by `become`
  or `become tap` (Rule 5.10), which end it;
- following `become` and `become tap` within one reaction never leads
  back to the same behavior with arguments of the same structure (Rule
  7.10). A hand-over is followed along every path of the code from the
  behavior's start that reaches it, whichever branch of an `if` or
  `match` it takes, and through the waits on that path, except a path
  that passes a press the behavior then takes (Rule 5.5): any other
  event, `full` (Rule 5.13) or an overdue timer (Rule 5.8) can be handed
  to the next behavior again in the same reaction (Rule 5.10), but a
  taken press is never handed on. A target given as a behavior value is
  followed through the arguments of each use, whose structure is known
  at compile time (Rule 7.10), so this check, like Rule 5.13's, is made
  on the whole program;
- `become`, with or without `tap`, ends the activation's code, like
  `return` in other languages: no statement may follow it in the same
  block. A statement after the `if`, `match` or loop that contains one
  is allowed, since it runs only on the paths that do not reach it;
- its local data has types with finitely many values (every type has,
  Rule 7.2);
- a loop whose number of iterations is not bounded at compile time
  carries no claim from one iteration into the next: on every path
  through its body back to its start, including the paths through the
  functions it calls (Rule 6.5), every claim begun on that path has
  been ended on it, by the tap that began it or by ending the item
  (Rule 3.13). The check is conservative: ending an item counts as
  ending a claim begun on the path only when both name the same
  compile-time value, or the same local variable not assigned in
  between.

*Reading:* a behavior never spins without waiting, never goes round
without time passing, never hands over
from behavior to behavior without waiting, never grows a call
stack, never piles up claims, and never needs unbounded memory. Each one compiles to a state
machine whose states are the places it can wait.

*Consequences:* every behavior lowers to a finite-state machine
(Principle 1.11), so the memory of a program is known at compile time
and every reaction ends, including one that hands over by `become`:
the number of hand-overs within one reaction, and so the number of
releases that `become tap` makes up (Rule 5.10), is bounded at compile
time (TVs 5.41–5.44). Together with Rules 5.13 and 5.14, every step of
a run does a bounded amount of work.

### Rule 5.18: Runs and the queue

At the start of a run the queue contains only the resident activations. The
made-up releases of ch. 4 (Rule 4.19, when the link between halves is
lost) are delivered like any release. Deep sleep (Rule 4.18) ends the
run between two steps: every claim ends, the report changes that result
are output (Rule 3.14), and then the queue, deferred events and timers
end with the run.

*Consequences:* losing the other half of a split keyboard releases its
keys through the same rules as real releases, so pending activations
decide as they would have for a real release.

## Examples

The behaviors below are used by the examples and test vectors. Branches
of a `match await` are its outcomes; `match await deferring` is a
deferring wait; `take` takes the press being reacted to;
`release(deferred)` matches a release whose press this activation has
deferred. Helper functions such as `word_key` are assumed, not
defined. The behaviors here are simpler illustrations than those of the
standard library: the library's `tap_or_hold` also takes a decision
function (Rule 9.6), and its combo is a check of expressiveness in
ch. 9's Examples.

**A simple tap-hold.** Taps when released within the term, otherwise
becomes its hold behavior.

```
behavior tap_or_hold(tap t: Behavior, hold h: Behavior, term d: Duration) {
  match await deferring {
    release(self)    => become tap t;
    after(d) | full  => become h;
  };
}
```

**A permissive tap-hold.** Also becomes the hold when another key is
pressed and released while its key is down.

```
behavior permissive(tap t: Behavior, hold h: Behavior, term d: Duration) {
  match await deferring {
    release(self)                       => become tap t;
    release(deferred) | after(d) | full => become h;
  };
}
```

**A combo of two keys.** Started by the first key's press; becomes the
result if the second key is pressed within the window, otherwise
becomes the first key's own behavior.

```
behavior combo2(second s: PhysicalKey, result r: Behavior, window w: Duration,
                otherwise o: Behavior) {
  match await deferring {
    press(other Key(k)) if k == s => { take; become r; };
    after(w) | full               => become o;
  };
}
```

A keymap that puts the keys `K0` and `K1` in a combo makes `K0`'s
binding `combo2(second: K1, result: Escape, window: 30ms, otherwise: …)`,
where `…` is `K0`'s own behavior, and `K1`'s the mirror image (this
revision has no combo declaration that writes these for the program;
ch. 8). The combo sees `K0`'s press before `K0`'s tap-hold only because
of this nesting.

**The owner's Backspace key.** Tap for Backspace, hold for Ctrl, and a
quick tap: pressing again soon after a tap keeps Backspace held, so the
host repeats it.

```
behavior bspc_ctrl() {
  match await deferring {
    release(self) => {
      tap Backspace;
      match await {                         // not deferring: deferred events go on
        press(self)  => { take; become Backspace; };
        after(150ms) => ();                 // finish
      };
    };
    after(200ms) | full => become LCtrl;
  };
}
```

**The reference Backspace behavior (design doc §4.4).** Not the owner's
configuration; a check that decisions can depend on other keys, have more
than two outcomes, and change after output has been committed.

```
behavior bspc_shift() {
  match await {
    release(self) => tap Backspace;
    press(other)  => become LShift;
    after(200ms)  => {
      claim Backspace;                      // the host repeats it
      match await {
        press(other)  => { end Backspace; become LShift; };
        release(self) => end Backspace;
      };
    };
  };
}
```

**A walk through the queue.** `K0 => permissive(tap: A, hold: LShift,
term: 200ms)`, `K1 => B`.

```text
press K0 (0)    queue []                → end of queue: K0's activation starts
                queue [K0]              → it waits deferring
press K1 (50)   K0 defers it
release K1 (70) K0 is waiting for release(deferred): reacts, becomes LShift
                LShift receives press K0 (0): claims LShift      → kb{LShift}
                then the deferred press K1 passes LShift            → end of queue:
                K1's activation starts, claims B                 → kb{LShift, B}
                then release K1 reaches K1's activation          → kb{LShift}
release K0 (120) reaches K0 (now LShift): ends its claim         → kb{}
```

**Watching outputs.** Caps Word is a shared state, an output mapping and a
resident behavior:

```
state caps_word: Bool = false;
mapping caps(c, mods) {
  if caps_word { Some(shift_letter(c)); } else { Some(c); };
}
resident end_caps_word {
  loop {
    match await {
      began(x) if caps_word && !word_key(x) => caps_word := false;
    };
  };
}
```

A key override is a single output mapping:

```
mapping bspc_del(c, mods) {
  if c == Kb(Backspace) && LShift in mods {
    Some(intent(Delete, suppress: #{LShift, RShift}));
  } else {
    Some(c);
  };
}
```

## Negative examples

Each is rejected statically; the test vectors give the verdicts.

- A loop that can go round without an `await` (TV 5.27).
- A behavior that calls itself other than by `become` (TV 5.28).
- A deferring wait without a `full` outcome (TV 5.29), or a reaction to
  `full` that defers again (TV 5.30).
- A behavior that lingers after its key's release without waiting for the
  key's next press (TV 5.31).
- Taking a release (TV 5.32).
- Beginning a claim in reaction to a claim-change event (TV 5.33).
- `become tap` followed by more code (TV 5.34).
- An output mapping that writes state (TV 5.35).
- A resident behavior that defers (TV 5.37).
- A loop that begins a claim on each press without ending it (TV 5.38).

## Test vectors

Vectors are read as the [Notation guide](02-notation.md#test-vectors) says. Unless a setup says otherwise, `A`, `B`, `S`, … in
outputs are host keys, every key not mentioned in the setup is bound to a
plain output item, keys are declared in the order `K0`, `K1`, `K2`, …,
the behaviors of the Examples are used, and the deferral capacity is
large enough not to be reached.

### TV 5.1 — No input at all *(dynamic)*

Setup: `K0 => A`.

| t (ms) | input | expected output |
|-------:|-------|-----------------|
| —      | —     | —               |

Follows from: Rules 5.2, 5.4, 3.15 (no claim change, no report change).

### TV 5.2 — Two keys pressed at the same timestamp *(dynamic)*

Setup: `K0 => A`, `K1 => B`.

| t (ms) | input                 | expected output        |
|-------:|-----------------------|------------------------|
| 10     | press K0              | kb{A}                  |
| 10     | press K1              | kb{A, B}               |
| 50     | release K0            | kb{B}                  |
| 60     | release K1            | kb{}                   |

The boundary delivers both presses at 10 in declaration order (Rule
4.14), so K0's press is processed first whatever the physical order.
Follows from: Rules 4.14, 5.4, 5.5.

### TV 5.3 — Release exactly at the end of the term *(dynamic)*

Setup: `K0 => tap_or_hold(tap: A, hold: LCtrl, term: 200ms)`.

| t (ms) | input      | expected output       |
|-------:|------------|-----------------------|
| 0      | press K0   | —                     |
| 200    | release K0 | kb{A}, kb{}       |

Then, separately:

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 200    | (timer)    | kb{LCtrl}       |
| 201    | release K0 | kb{}            |

Follows from: Rules 5.3, 5.4 (the release comes before the timer at 200),
5.10.

### TV 5.4 — Two tap-hold keys rolled *(dynamic)*

Setup: `K0 => tap_or_hold(tap: A, hold: LCtrl, term: 200ms)`,
`K1 => tap_or_hold(tap: S, hold: LAlt, term: 200ms)`.

| t (ms) | input      | expected output                 |
|-------:|------------|---------------------------------|
| 0      | press K0   | —                               |
| 50     | press K1   | — (deferred by K0)              |
| 80     | release K0 | kb{A}, kb{}                 |
| 130    | release K1 | kb{S}, kb{}                 |

At 80, K0 taps and finishes; the deferred press of K1 is let through, reaches
the end of the queue and starts K1's tap-hold, with event time 50, so its
term ends at 250. K0's release then follows and is deferred by K1, which lets
it through at 130, to no effect. Follows from: Rules 5.5, 5.6, 5.7, 5.9,
5.10, 5.12.

### TV 5.5 — A plain key pressed during a tap-hold's term *(dynamic)*

Setup: `K0 => tap_or_hold(tap: A, hold: LCtrl, term: 200ms)`, `K1 => B`.

| t (ms) | input      | expected output                    |
|-------:|------------|------------------------------------|
| 0      | press K0   | —                                  |
| 50     | press K1   | —                                  |
| 120    | release K0 | kb{A}, kb{}, kb{B}                 |
| 150    | release K1 | kb{}                               |

Follows from: Rules 5.6, 5.7, 5.10, 5.12.

### TV 5.6 — Permissive hold: another key pressed and released *(dynamic)*

Setup: `K0 => permissive(tap: A, hold: LShift, term: 200ms)`, `K1 => B`.

| t (ms) | input      | expected output                          |
|-------:|------------|------------------------------------------|
| 0      | press K0   | —                                        |
| 50     | press K1   | —                                        |
| 70     | release K1 | kb{LShift}, kb{LShift, B}, kb{LShift}    |
| 120    | release K0 | kb{}                                     |

Follows from: Rules 5.5, 5.6, 5.7, 5.10. (The walk-through in Examples
traces this vector.)

### TV 5.7 — A replayed tap-hold whose term ended while it was held *(dynamic)*

Setup: `K0 => tap_or_hold(tap: A, hold: LShift, term: 200ms)`,
`K1 => tap_or_hold(tap: S, hold: LCtrl, term: 100ms)`.

| t (ms) | input      | expected output                    |
|-------:|------------|------------------------------------|
| 0      | press K0   | —                                  |
| 50     | press K1   | —                                  |
| 180    | release K0 | kb{A}, kb{}, kb{LCtrl}             |
| 250    | release K1 | kb{}                               |

At 180, K0 taps and finishes. The press of K1 is replayed with event time
50, so K1's term ends at 150; that timer is before the step time 180, so
it fires during the replay and K1 becomes `LCtrl`, claimed at 180. Had K1
been replayed with the time of the decision instead, it would have
become a tap at 250, although the finger was down for 200 ms. Follows
from: Rules 5.7, 5.8, 5.9, 5.10.

### TV 5.8 — A key pressed during a layer-tap's term uses the chosen layer *(dynamic)*

Setup: `type Layer = Nav;`, `state layers: Set<Layer> = #{};`,
`K0 => tap_or_hold(tap: Space, hold: momentary(Nav), term: 200ms)`,
`K1 => if Nav in layers { Down; } else { J; }`. (`momentary` as in
ch. 8.)

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 50     | press K1   | —               |
| 200    | (timer)    | kb{Down}        |
| 260    | release K1 | kb{}            |
| 300    | release K0 | —               |

At 200, K0 becomes `momentary(Nav)`, which adds `Nav` to `layers` on
receiving the press; the deferred press of K1 is then let through and the keymap, applied
now, gives `Down`. Follows from: Rules 3.9, 5.7, 5.10.

### TV 5.9 — Combo completed *(dynamic)*

Setup: `K0 => combo2(second: K1, result: Escape, window: 30ms,
otherwise: tap_or_hold(tap: A, hold: LCtrl, term: 200ms))`;
`K1 => combo2(second: K0, result: Escape, window: 30ms, otherwise: B)`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 20     | press K1   | kb{Escape}      |
| 90     | release K1 | —               |
| 100    | release K0 | kb{}            |

K0's activation takes K1's press and becomes `Escape`, which claims `Escape`
and ends the claim at the release of its own key, K0. K1's release
reaches K0's activation, which received K1's press, and passes. (This
combo's result ends at its own key's release; the combo written in
ch. 9's Examples ends it at either key's release.) Follows
from: Rules 5.5, 5.10, 3.7.

### TV 5.10 — Second key exactly at the end of the combo window *(dynamic)*

Setup: as TV 5.9.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 30     | press K1   | kb{Escape}      |
| 100    | release K0 | kb{}            |
| 110    | release K1 | —               |

Follows from: Rule 5.4 (the press comes before the timer at 30).

### TV 5.11 — Combo not completed; the term still counts from the press *(dynamic)*

Setup: as TV 5.9.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 30     | (timer)    | —               |
| 200    | (timer)    | kb{LCtrl}       |
| 210    | release K0 | kb{}            |

Then, separately:

| t (ms) | input      | expected output              |
|-------:|------------|------------------------------|
| 0      | press K0   | —                            |
| 60     | press K1   | —                            |
| 100    | release K1 | —                            |
| 150    | release K0 | kb{A}, kb{}, kb{B}, kb{}     |

At 30 the combo gives up and becomes the tap-hold, which receives K0's
press with its original timestamp 0, so its term ends at 200, not 230. In
the second table, K1's press and release are held by the tap-hold and
replayed after its tap: K1's press starts K1's combo, whose window ends at
90, before the replayed release at 100, so it becomes `B` during the
replay.
Follows from: Rules 5.6, 5.7, 5.10.

### TV 5.12 — Nested tap-holds measure from the same press *(dynamic)*

Setup: `K0 => tap_or_hold(tap: A, term: 200ms,
hold: tap_or_hold(tap: B, hold: C, term: 500ms))`.

| t (ms) | input      | expected output   |
|-------:|------------|-------------------|
| 0      | press K0   | —                 |
| 350    | release K0 | kb{B}, kb{}   |

Then, separately:

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 500    | (timer)    | kb{C}           |
| 600    | release K0 | kb{}            |

At 200 the outer tap-hold becomes the inner one, which receives the press
at 0; its term ends at 500. Follows from: Rules 5.8, 5.10.

### TV 5.13 — The owner's Backspace key *(dynamic)*

Setup: `K0 => bspc_ctrl()`.

| t (ms) | input      | expected output          |
|-------:|------------|--------------------------|
| 0      | press K0   | —                        |
| 100    | release K0 | kb{Backspace}, kb{}  |
| 180    | press K0   | kb{Backspace}            |
| 900    | release K0 | kb{}                     |

Then, separately, a press after the quick-tap window starts a new
activation:

| t (ms) | input      | expected output          |
|-------:|------------|--------------------------|
| 0      | press K0   | —                        |
| 100    | release K0 | kb{Backspace}, kb{}  |
| 250    | (timer)    | —                        |
| 400    | press K0   | —                        |
| 600    | (timer)    | kb{LCtrl}                |
| 650    | release K0 | kb{}                     |

At 250 the quick-tap window ends and the first activation finishes. The
press at 400 starts a new one, whose term ends at 600. Follows from:
Rules 5.5, 5.10, 5.12, 5.14.

### TV 5.14 — A lingering activation takes its key's next press *(dynamic)*

Setup: `K0 => bspc_ctrl()`, `K1 => B`.

| t (ms) | input      | expected output    |
|-------:|------------|--------------------|
| 0      | press K0   | —                  |
| 100    | release K0 | kb{Backspace}, kb{} |
| 120    | press K1   | kb{B}              |
| 140    | press K0   | kb{B, Backspace}   |
| 160    | release K1 | kb{Backspace}      |
| 200    | release K0 | kb{}               |

After its tap, K0's activation waits without deferring, so K1's events pass
it. At 140 it takes K0's press: no second activation of K0 starts.
Follows from: Rules 5.5, 5.6, 5.14.

### TV 5.15 — The deferral capacity is reached *(dynamic)*

Setup: deferral capacity 2;
`K0 => tap_or_hold(tap: A, hold: LCtrl, term: 200ms)`; `K1 => B`,
`K2 => C`, `K3 => D`.

| t (ms) | input      | expected output                                   |
|-------:|------------|---------------------------------------------------|
| 0      | press K0   | —                                                 |
| 10     | press K1   | —                                                 |
| 20     | press K2   | —                                                 |
| 30     | press K3   | kb{LCtrl}, kb{LCtrl, B}, kb{LCtrl, B, C}, kb{LCtrl, B, C, D} |
| 100    | release K0 | kb{B, C, D}                                       |

At 30 K0 defers 2 events and K3's press would be a third, so K0 receives
`full` and becomes `LCtrl`; the deferred presses are let through, then K3's
press passes. Follows from: Rules 5.10, 5.13.

### TV 5.16 — The reference Backspace behavior: tap and hold *(dynamic)*

Setup: `K0 => bspc_shift()`, `K1 => B`.

| t (ms) | input      | expected output                |
|-------:|------------|--------------------------------|
| 0      | press K0   | —                              |
| 100    | release K0 | kb{Backspace}, kb{}        |
| 300    | press K0   | —                              |
| 350    | press K1   | kb{LShift}, kb{LShift, B}      |
| 380    | release K1 | kb{LShift}                     |
| 400    | release K0 | kb{}                           |

Follows from: Rules 5.3, 5.5, 5.10.

### TV 5.17 — The reference Backspace behavior: held, then another key *(dynamic)*

Setup: as TV 5.16.

| t (ms) | input      | expected output                          |
|-------:|------------|------------------------------------------|
| 0      | press K0   | —                                        |
| 200    | (timer)    | kb{Backspace}                            |
| 500    | press K1   | kb{}, kb{LShift}, kb{LShift, B}          |
| 550    | release K1 | kb{LShift}                               |
| 600    | release K0 | kb{}                                     |

From 200 to 500 the host repeats Backspace (not part of the program's
meaning, Rule 3.5). At 500 the activation ends its claim, becomes
`LShift`, and K1's press passes it. Follows from: Rules 5.1, 5.3, 5.10.

### TV 5.18 — Timers with the same deadline *(dynamic)*

Setup: `K0 =>` a behavior that claims `A` 100 ms after its press and ends
the claim at its release; `K1 =>` the same with `B` and 50 ms.

| t (ms) | input      | expected output       |
|-------:|------------|-----------------------|
| 0      | press K0   | —                     |
| 50     | press K1   | —                     |
| 100    | (timer)    | kb{A}, kb{A, B}   |
| 150    | release K0 | kb{B}                 |
| 160    | release K1 | kb{}                  |

Both timers are due at 100; K0's activation is ahead of K1's. Follows
from: Rule 5.4.

### TV 5.19 — A resident activation sees presses first and takes them *(dynamic)*

Setup: `state locked: Bool = false;`; a resident behavior that, for every
press: if it is a press of `K9`, flips `locked` and takes it; otherwise, if
`locked`, takes it; otherwise lets it pass. `K0 => B`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K9   | —               |
| 20     | release K9 | —               |
| 100    | press K0   | —               |
| 150    | release K0 | —               |
| 200    | press K9   | —               |
| 220    | release K9 | —               |
| 300    | press K0   | kb{B}           |
| 350    | release K0 | kb{}            |

The resident activation is at the front of the queue. Releases of taken
presses reach it and pass; they reach no other activation. Follows from:
Rules 3.10, 5.2, 5.5.

### TV 5.20 — A release reaches its activation ahead of a pending one *(dynamic)*

Setup: `K0 => tap_or_hold(tap: A, hold: LCtrl, term: 200ms)`, `K1 => B`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K1   | kb{B}           |
| 10     | press K0   | —               |
| 50     | release K1 | kb{}            |
| 210    | (timer)    | kb{LCtrl}       |
| 260    | release K0 | kb{}            |

K1's activation started before K0's, so it is ahead in the queue: K1's
release reaches it and ends its claim at once, although K0 is pending.
The release then passes on to K0, which defers it; when K0 becomes `LCtrl`
at 210 it is let through and has no further effect. Follows from: Rules
5.2, 5.5, 5.6, 5.7.

### TV 5.21 — A deferred release reaches its activation late *(dynamic)*

Setup: `K0 => tap_or_hold(tap: A, hold: LCtrl, term: 200ms)`, `K1 => B`.

| t (ms) | input      | expected output                    |
|-------:|------------|------------------------------------|
| 0      | press K0   | —                                  |
| 20     | press K1   | —                                  |
| 40     | release K1 | —                                  |
| 200    | (timer)    | kb{LCtrl}, kb{LCtrl, B}, kb{LCtrl} |
| 220    | release K0 | kb{}                               |

K1's press and release are deferred together and replayed in order: its
activation starts and then receives its release, both at step time 200.
Follows from: Rules 5.5, 5.6, 5.7.

### TV 5.22 — Link loss releases go through the queue *(dynamic)*

Setup: a split keyboard; `K0` (left) `=> tap_or_hold(tap: A, hold:
LCtrl, term: 200ms)`, `K1` (right) `=> B`. The link is lost at 100 with
both keys held, and the right half's keys are released (Rule 4.19).

| t (ms) | input                 | expected output        |
|-------:|-----------------------|------------------------|
| 0      | press K0              | —                      |
| 50     | press K1              | —                      |
| 100    | release K1 (made up)  | —                      |
| 200    | (timer)               | kb{LCtrl}, kb{LCtrl, B}, kb{LCtrl} |

Follows from: Rules 4.19, 5.18, 5.6, 5.7.

### TV 5.23 — Deep sleep ends everything *(dynamic)*

Setup: deep sleep is declared with a duration of 1000 ms (Rule 4.18).
`K1 =>` a behavior that, when its key is released, claims `LShift` and
waits for any other press (a one-shot Shift).

| t (ms) | input           | expected output |
|-------:|-----------------|-----------------|
| 0      | press K1        | —               |
| 10     | release K1      | kb{LShift}      |
| 1010   | (deep sleep)    | kb{}            |

At 1010, no key is pressed and 1000 ms have passed since the last input
event, so the keyboard sleeps; the claim of `LShift` ends and its report
change is output first, so the host is not left with Shift held. Had
`K1` still been held, the keyboard would not sleep. Follows from: Rules
4.18, 5.18.

### TV 5.24 — Caps Word ends at a non-letter *(dynamic)*

Setup: the Caps Word example; `K9 =>` a behavior that sets `caps_word` to
true and finishes; `K0 => H`, `K1 => Space`.

| t (ms) | input      | expected output     |
|-------:|------------|---------------------|
| 0      | press K9   | —                   |
| 10     | release K9 | —                   |
| 100    | press K0   | kb{LShift, H}       |
| 150    | release K0 | kb{}                |
| 200    | press K1   | kb{Space}           |
| 250    | release K1 | kb{}                |
| 300    | press K0   | kb{H}               |
| 350    | release K0 | kb{}                |

At 200 the claim of `Space` produces `began(Space)`, delivered after the
press's delivery; the resident sets `caps_word` to false, the mapping is
recomputed and the report does not change. Follows from: Rules 5.15, 5.16.

### TV 5.25 — A key override follows the modifier *(dynamic)*

Setup: the key override example; `K0 => LShift`, `K1 => Backspace`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | kb{LShift}      |
| 50     | press K1   | kb{Delete}      |
| 120    | release K0 | kb{Backspace}   |
| 300    | release K1 | kb{}            |

At 50 the report's modifiers include `LShift`, so the mapping replaces
`Backspace`, and the mapped list is `LShift`, then `Delete` suppressing
both Shifts;
the newer claim decides `LShift` (Rule 3.14), so Shift is not reported.
At 120 `LShift` is no longer claimed, so the mapping leaves `Backspace` as
it is. Follows from: Rules 3.14, 5.16.

### TV 5.26 — A lingering behavior that waits for its key's press *(static)*

```
behavior one_shot(m: Modifier) {
  match await { release(self) => (); };
  claim m;
  match await {
    press(self)  => { take; end m; };        // pressed again: cancel
    press(other) => {                        // the next key gets m
      match await {
        release(other) => end m;
        press(self)    => { take; end m; };
      };
    };
  };
}
```

Expected: **accepted** — after its key's release, every wait includes
`press(self)`, and each reaction to it takes the press and finishes.
Without the inner `press(self)` arm the verdict would be **error**.
Follows from: Rule 5.14.

### TV 5.27 — A loop without a wait *(static)*

```
behavior spin() { loop { tap A; }; }
```

Expected: **error** — the loop can go round without an `await`. Follows
from: Rule 5.17.

### TV 5.28 — A behavior that calls itself *(static)*

```
behavior again(n: Int) { tap A; again(n); }
```

Expected: **error** — a behavior may continue as another behavior only by
`become` (with or without `tap`). Follows from: Rule 5.17.

### TV 5.29 — A deferring wait without `full` *(static)*

```
behavior th() {
  match await deferring { release(self) => tap A; after(200ms) => become LCtrl; };
}
```

Expected: **error** — the deferring wait has no `full` outcome. Follows
from: Rule 5.13.

### TV 5.30 — Deferring again after `full` *(static)*

```
behavior th2() {
  match await deferring {
    release(self) => tap A;
    after(200ms)  => become LCtrl;
    full          => become th2();
  };
}
```

Expected: **error** — following `full` from `th2` leads back to `th2`.
(`full => become tap_or_hold(…)` would be accepted: `tap_or_hold`'s own
`full` leads to its hold behavior and stops.) Follows from: Rule 5.13.

### TV 5.31 — Lingering without waiting for the key's press *(static)*

```
behavior late() {
  match await { release(self) => (); };
  match await { after(500ms) => tap A; };
}
```

Expected: **error** — after its key's release the behavior waits without
`press(self)`. Follows from: Rule 5.14.

### TV 5.32 — Taking a release *(static)*

```
behavior grab() { match await { release(other) => take; }; }
```

Expected: **error** — only a press can be taken. Follows from: Rule 5.5.

### TV 5.33 — Claiming in reaction to a claim-change event *(static)*

```
resident pair { loop { match await { began(us.LeftParen) => tap us.RightParen; }; }; }
```

Expected: **error** — a reaction to a claim-change event begins a claim
(the tap begins one). Follows from: Rule 5.15.

### TV 5.34 — Code after tapping a behavior *(static)*

```
behavior twice() {
  match await { release(self) => { become tap tap_or_hold(tap: A, hold: B, term: 200ms); tap C; }; };
}
```

Expected: **error** — `become tap` ends the behavior's code, so `tap C`
after it in the same block is not allowed. (`tap C` alone, or
`tap A; tap C` with output items, is accepted.) Follows from: Rules
5.10, 5.17.

### TV 5.35 — An output mapping that writes state *(static)*

```
state seen: Bool = false;
mapping m(c, mods) { seen := true; Some(c); }
```

Expected: **error** — an output mapping performs no effects. Follows from:
Rule 5.16.

### TV 5.36 — Claim-change events during a replay *(dynamic)*

Setup: as TV 5.24, and `K5 => tap_or_hold(tap: A, hold: LCtrl, term:
200ms)`.

| t (ms) | input      | expected output                               |
|-------:|------------|-----------------------------------------------|
| 0      | press K9   | —                                             |
| 10     | release K9 | —                                             |
| 100    | press K5   | —                                             |
| 110    | press K1   | —                                             |
| 120    | press K0   | —                                             |
| 150    | release K5 | kb{LShift, A}, kb{}, kb{Space}, kb{Space, H}  |

At 150, K5 taps and finishes, and K1's press is replayed: `Space` is
claimed and `began(Space)` is delivered at once, so `caps_word` is false
before K0's press is replayed, and `H` is not shifted, as in TV 5.24.
Had the claim-change events waited until the end of the replay, `H`
would have been shifted. Follows from: Rules 5.7, 5.15, 5.16.

### TV 5.37 — A resident behavior that defers *(static)*

```
resident wait_all { match await deferring { after(1s) | full => (); }; }
```

Expected: **error** — a resident activation cannot use a deferring wait.
Follows from: Rule 5.6.

### TV 5.38 — Claims piled up by a loop *(static)*

```
behavior pile() {
  loop {
    match await {
      press(other)  => claim A;
      release(self) => become noop();
    };
  };
}
```

Expected: **error** — the path through the loop body that takes
`press(other)` begins a claim of `A` and returns to the start of the
loop without ending it, so the claims could grow with every press.
Follows from: Rule 5.17.

### TV 5.39 — A claim begun and ended in one iteration *(dynamic)*

```
behavior echo() {
  loop {
    match await {
      press(other) => {
        claim A;
        match await { release(other) => end A; release(self) => { end A; become noop(); }; };
      };
      release(self) => become noop();
    };
  };
}
```

`K0 => echo()`, `K1 => B`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 10     | press K1   | kb{A}, kb{A, B} |
| 20     | release K1 | kb{B}, kb{}     |
| 30     | release K0 | —               |

Expected: **accepted**, with the output shown. Every path through the
loop body ends the claim it began or becomes another behavior, so the
loop holds at most one claim of its own. At 10 the press of K1 reaches
K0's activation first, which claims `A`, and then starts K1's
activation, which claims `B`; at 20 the release reaches K0's activation
first, which ends `A`, then K1's, which ends `B`. Follows from: Rules
5.17, 3.13, 5.5, 3.15.

### TV 5.40 — Ending one of two claims of one item *(dynamic)*

```
behavior twice() {
  claim A;
  claim A;
  match await {
    press(other)  => { end A; match await { release(self) => (); }; };
    release(self) => ();
  };
}
```

`K0 => twice()`, `K1 => noop()`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | kb{A}, kb{}, kb{A} |
| 10     | press K1   | —               |
| 20     | release K0 | kb{}            |

At 0 the second claim of `A` begins while `A` is reported, so `A` is
released and reported again (Rule 3.16), as for claims of two
activations. At 10 `end A` ends the more recent of the two claims; the
other keeps `A` reported until the activation finishes at 20. Follows
from: Rules 3.13, 3.14, 3.15, 3.16, 5.12.

### TV 5.41 — A cycle of `become` without a wait *(static)*

```
state hurry: Bool = true;
behavior ping() {
  if hurry {
    become pong();
  } else {
    match await { release(self) => (); };
  };
}
behavior pong() { become ping(); }
keymap keys { K0 => ping(); }
```

Expected: **error** — `ping` can become `pong` without passing an
`await`, and `pong` becomes `ping`. The other branch of the `if` waits,
but `hurry` is read at run time, so the path through the first branch
counts. Follows from: Rules 5.17, 7.20.

### TV 5.42 — A cycle through a behavior argument *(static)*

```
behavior hand_to(next: Behavior) { become next; }
behavior again() { become hand_to(next: again()); }
keymap keys { K0 => again(); }
```

Expected: **error** — `again` becomes `hand_to`, whose argument `next`
is `again`, so the hand-overs go round without a wait. Follows from:
Rules 5.17, 7.10.

### TV 5.43 — A cycle through a wait for a release *(static)*

```
behavior tick() { match await { release(self) => become tock(); }; }
behavior tock() { become tick(); }
keymap keys { K0 => tick(); }
```

Expected: **error** — `tick` waits, but for a release, which it cannot
take: when `tick` becomes `tock` on K0's release, `tock` is handed K0's
press and then that release again (Rule 5.10), becomes `tick` at once,
and `tick` becomes `tock` again on the same release, within one
reaction. Follows from: Rules 5.5, 5.10, 5.17.

### TV 5.44 — A cycle through a taken press *(static)*

```
behavior first() {
  match await {
    press(other)  => { take; become second(); };
    release(self) => ();
  };
}
behavior second() { become first(); }
keymap keys { K0 => first(); }
```

Expected: **accepted** — the way round passes a press that `first`
takes, and a taken press is never handed on (Rule 5.10), so `first`
waits for a new event each time. Follows from: Rules 5.5, 5.10, 5.17.

## Decisions and Claude's calls

Decided with the owner:

- **One queue, ordered by start.** Activations form a queue; an event goes
  from the front; each activation that waits for it takes it, defers it
  or lets it pass; deferred events continue from just behind the deferring activation.
  Combos, tap dances and tap-holds are ordinary behaviors; which sees a
  press first follows from the keymap's nesting, not from a fixed stage
  order. Rejected: fixed stages (a recognition stage before behaviors),
  which would turn one framework's call order into the specification,
  and user-declared priorities, which need conflict rules of their own.
- **Replay with original timestamps.** Deferred events keep their timestamps;
  timers count from them and fire during replay in their place; outputs
  are made at the current step. Replayed events see the outcome of the
  decision that deferred them.
- **Resident activations are ordinary.** They start first, so they are at
  the front; they see every event first and may take presses.
- **Releases travel the whole queue and cannot be taken.** They can be
  deferred; they always reach the activation that received the press.
- **Deferred events have one declared capacity.** When it is reached, the
  activation that would defer one more receives `full` and must decide.
  Deferring without a timeout is allowed and warned about (Rule 7.20).
- **At most one activation per input source.** A lingering activation
  waits for its key's next press and takes it or finishes.
- **Input events before timers at the same timestamp**, so "within *d*"
  is inclusive.
- **Output mappings and claim-change events** for features that watch
  outputs; reactions to claim-change events cannot begin claims.
- **Within one activation: `become` (with or without `tap`) only.** No behaviors run
  side by side inside an activation and nothing is canceled from
  outside. A became behavior starts as of the key's most recent press,
  so a combo or a nested tap-hold does not shift a term. Concurrent child
  behaviors can be added later without breaking programs; ch. 9's
  library does not need them.
- **The Backspace example of the design doc (§4.4)** is a check of
  expressiveness, not the owner's configuration; the owner's own key
  (tap Backspace, hold Ctrl, quick tap) is TV 5.13.
- **"Defer", not "hold back" or "buffer", for keeping events back** (owner's
  review of the pull request): *deferring wait*, *deferred events*,
  *deferral capacity*, `match await deferring`. "Hold" would be read as the
  hold of tap-hold or as a key held down, as ch. 3 noted when it chose
  *claim*; "hold" and "held" now mean only those. "Buffer" names a place
  that stores data, not what happens to an event. "Defer" is the term of
  UML state machines for the same idea: an event deferred in a state is
  kept and dispatched again once a state is reached that does not defer
  it (OMG, *Unified Modeling Language*, version 2.5.1, 2017, clause 14,
  state machines).
  Ch. 1 (Principles 1.6, 1.10, 1.11) and ch. 3 (the *Effect* concept,
  Rule 3.4) use "defer" in the same places.

*Claude's calls:*

- Pending means deferring events (Concepts); undecided activations that
  defer nothing do not affect others.
- Deferring is a property of a wait (Rule 5.6), not a separate effect: an
  activation lets its deferred events through when it next waits without
  deferring, becomes, taps or finishes. No explicit "let through" operation
  is needed by any example.
- An event that reaches a deferring activation joins its deferred events after
  that activation reacts to it, if it is waiting for it (Rule 5.5).
- Timers of activations behind a pending activation wait until the
  events ahead of them are let through (Rule 5.8), so their decisions do
  not depend on the decision time of the activation ahead.
- `become` ends the claims of the behavior it replaces (Rule 5.10), as
  finishing does. `become tap` is a become with a made-up press and
  release; nothing may follow either form in its block, while `tap` of
  an output item or key intent may come anywhere.
- Claim-change events are delivered after the delivery that caused them,
  in order, from the front of the queue, within the same step (Rule
  5.15). They are never deferred and never taken (see the revision
  below).
- Output mappings rewrite the list of claims rather than produce reports,
  so Rules 3.14 and 3.16 keep deciding modifiers and repeated items; they
  read shared state but not host state, like the keymap (Rule 4.24).
  Reports are recomputed after writes of state that a mapping reads.
- Loops must wait on every iteration; recursion only through `become`
  (Rule 5.17).
- The made-up releases of a lost link go through the queue like real ones;
  deep sleep ends the queue with the run (Rule 5.18).
- The deferral capacity has a standard-library default (Rule 5.13).
- *After a fresh-reader review:*
  - Resident activations cannot defer (Rule 5.6). Earlier discussion said
    they may, with a warning; but a resident has no key whose release
    ends its deferring, so it could keep a release from its activation
    forever, against Rule 3.10. No example needs it: locking the keyboard
    takes presses rather than deferring them.
  - Claim-change events are delivered right after each event's delivery,
    also during a replay, and are never deferred (Rules 5.5, 5.15), so deferring
    keys does not change what Caps Word does to them (TV 5.36), and they
    do not use the deferral capacity.
  - `full` comes after any reaction to the event that would be deferred, so a
    tap-hold at capacity still taps when its own key is released. The
    reaction to `full` may hand over to another undecided behavior (a
    combo giving up in favor of a tap-hold); what is forbidden is a chain
    of `full` outcomes that comes back to itself. These checks, and those
    of Rules 5.14 and 5.15, are made on the whole program once behavior
    arguments are known (Rule 5.13).
  - Rule 5.14's obligation applies whenever the key is released as far
    as the activation knows, and lapses after it takes a new press.
  - An activation has at most one timer, discarded when its wait ends
    (Rule 5.3). Guards on outcomes are allowed; an event whose guard is
    false does not end the wait.
  - Becoming a behavior hands it the deferred events one at a time, each
    continuing behind before the next (Rule 5.10).
  - Whether `tap` is the plain tap or a become depended on the operand's
    type; revised with the owner (#52), below.
  - Output mappings rewrite claim by claim, keeping each replacement at
    the place of its claim (Rule 5.16), so Rules 3.14 and 3.16 stay
    well-defined.
  - Loops may also have a number of iterations bounded at compile time
    (Rule 5.17), as Principle 1.11 allows.
  - A timer that is not due counts, for Rules 4.13, 4.21 and 4.25, as
    processed in the step that lets it go (Rule 5.4). This reads ch. 4's
    "timers are processed by *t* + *L*" as applying to timers that are
    due; ch. 4's text now says so (revised in the consistency review).
  - Deep sleep ends the run between steps (Rule 5.18); it outputs
    nothing in this first version, revised in the consistency review
    below.
- Ch. 3 is revised alongside this chapter: Rules 3.4, 3.14 and 3.15 now
  mention claim-change events and output mappings, Rule 3.8's
  consequence counts three declarations that are not behaviors, and the
  open questions this chapter settles point here. Ch. 1's Principle 1.5
  consequence lists output mappings beside the keymap and indicator
  bindings.
- *Revised with ch. 7:* an output mapping gives at most one replacement
  for a claim, and reads the modifiers of the keyboard report derived
  from the claims it receives instead of the whole list (Rule 5.16,
  Rule 7.19). No expected output of a test vector changes; the examples
  and TV 5.35 use the new form.
- *Revised with ch. 9:* a replacement made by an output mapping that
  differs from its claim moves to the end of the list, rather than
  keeping the age of the claim it replaces (Rule 5.16), so a key
  override does not depend on the order in which the modifier and the
  key were pressed (TVs 9.32, 9.37). Guards of waits may only read and
  are evaluated when an event is offered (Rule 5.3). For a resident,
  "any input source other than its own" is any input source (Rule 5.3),
  and Rule 5.14 applies to behaviors the keymap can start. No expected
  output of a test vector of this chapter changes.
- *Revised with the memory bound (Rule 7.27):* the review of the rule
  found that a looping behavior could pile up claims without
  bound. The owner chose to bound them statically: Rule 5.17 forbids a
  loop that is not bounded at compile time from carrying a claim into
  its next iteration (TVs 5.38, 5.39). *Claude's call:* ending an item
  ends the activation's most recently begun claim of it, and does
  nothing if there is none (Rule 3.13; TV 5.40).
- *In the consistency review of the whole specification:*
  - Decided with the owner: `become` and tapping a behavior end the
    code like `return`, so only a statement after one in the same block
    is an error, and a statement after the enclosing `if`, `match` or
    loop is allowed (Rule 5.17); "the last thing on its path" left
    *path* undefined, and read strictly it rejected ch. 9's `linger`.
    Deep sleep ends every claim with output before the run ends (Rule
    5.18; TV 5.23 shows a claim ending when the keyboard sleeps).
  - *Claude's calls:* a become or tap fires overdue timers during the
    hand-over even when nothing is replayed (Rule 5.8); the ban on
    deferring covers the behaviors a resident reaches by `become` (Rule
    5.6); "How to read the rules" lists host state and collected
    claim-change events in a configuration and maps Rules 5.17–5.18;
    TV 5.33 qualifies its host-layout constants; two decision bullets
    that contradicted later ones are corrected.
- *Revised with the owner (#52):* tapping a behavior is written
  `become tap y` (Rule 5.10), and `tap` takes only output items and key
  intents (Rule 5.11). Before, one keyword had both meanings, chosen by
  the operand's type, and only the behavior form ended the code; now
  whether code goes on shows in a statement's first word. Rejected: a
  new keyword such as `relay y` (it does not say that the key is
  pressed and released), `become y tapped` (a word at the end changes
  the meaning of the one at the start), and moving the item form into
  the library as `claim x; end x;` (it lengthens the most common
  statement for the same gain).
- *Revised for the device work (milestone 4):* decided with the owner
  (2026-12-15, #59), a cycle of `become` and `become tap` within one
  reaction is an error (Rule 5.17; TVs 5.41–5.44). Without it a reaction
  could hand over forever, which Rule 7.16's promise that every reaction
  ends did not cover, and the storage for events waiting for their
  replay had no bound (#61, Rule 7.27). A wait does not break such a
  cycle unless the behavior takes the press it waited for: every other
  event, `full` and an overdue timer can be handed to the next behavior
  again in the same reaction (TV 5.43). Rejected: checking only cycles
  that pass no `await`, which left TV 5.43 running forever; a run-time
  limit on hand-overs, which would make an accepted program fail at run
  time. *Claude's calls:* the check follows behavior values through
  their arguments, which Rule 7.10 makes exact; "the same behavior"
  means the same declaration with arguments of the same structure, so
  nesting one library behavior in another (`flow_tap` around
  `flow_tap`) is no cycle.
- *Revised in the retrospective of milestone 4 (2026-12-17):* decided
  with the owner, a duration that Rule 5.17's zero-timeout check counts
  as known is one compile-time evaluable at the behavior's use, as
  Rule 7.10 defines it, so a duration that another behavior or a
  function hands on from its own parameter is known (#106). The rule
  had said "from constants and the arguments of the behavior's use",
  which an implementation had read as excluding such an argument.

## Open questions left

- The form of effects in types, including how a behavior obtains elapsed
  durations such as how long its key was held: settled in ch. 6 (Rules
  6.1–6.8; elapsed durations are not values).
- Shared state written by a behavior that is replaced by `become` stays
  written. Scoped writes, undone when the behavior that made them ends,
  would make stuck states impossible: settled in ch. 6 (Rule 6.7); how
  layers use them: settled in ch. 8 (scoped adds, Rule 8.8).
- Concurrent child behaviors with cancellation: ch. 9's library does
  not need them; they can be added later.
- The static checks of Rules 5.13, 5.14, 5.15 and 5.17, and the reports
  of ch. 7: whether `full` is reachable for a given capacity, deferring
  without a timeout, conflicting output mappings: settled in ch. 7
  (Rules 7.20, 7.21, 7.24).
- Where the deferral capacity is declared: settled in ch. 10 (in `main`,
  Rule 10.11); its default is
  settled in ch. 9 (Rule 9.4).
- How keymap declarations such as combos translate into nested behaviors:
  ch. 8 has no combo declaration in this revision and leaves it open.
- Whether a behavior should keep a tapped key intent claimed until the
  next key press: settled in ch. 9 (it does not).
- Receiving host state that HID LED reports do not carry (design doc §8).
