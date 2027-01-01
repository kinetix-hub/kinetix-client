# Scripts

Scripts are written in [Luau](https://luau.org), and say what a window does. That of an addon is `main.luau`. It runs once,
when the addon is turned on or a file is saved; after that, only the functions that it left waiting are called.

```lua
local window = ui.window("hello")

window:on("click", ".remove", function(event)
    print("remove " .. event.item.name)
end)
```

A script does not touch the elements of a window. It changes the data, and the window shows it.

## Windows

| Function | What it does |
|---|---|
| `ui.window(id)` | a window of the addon |
| `window:open()` | opens it |
| `window:close()` | closes it |
| `window:on(event, selector, run)` | calls `run(event)` when it happens in an element that the [selector](styles.md#selectors) chooses, or in something inside it |
| `ui.menu(entries, run)` | opens a menu at the pointer, and calls `run(id)` with what was chosen |

When more than one of your functions waits for the same event, they are called in the order in which you added them.

`event.id` is the `id` of the element. `event.item` is the item of the `for` that the element is in. `event.word`
is the word that was pressed, in `lines` that have words to press. `event.shift` is whether Shift was held.

```lua
window:on("right-click", ".person", function(event)
    ui.menu({
        { id = "copy", text = "Copy", shortcut = "Ctrl+C" },
        "-",
        { id = "friend", text = "Friend", checked = true },
        { id = "gone", text = "Not now", disabled = true },
    }, function(id)
        print(id)
    end)
end)
```

Instead of `text`, `tr` is the name of a text of the language, where `{name}` is the `name` of the entry. A menu has from 1 to 64 entries, and `"-"` is a line between them.

## Events

| Event | When |
|---|---|
| `click` | it was pressed and released |
| `double-click` | the second of two quick clicks |
| `right-click` | the same, with the other button of the mouse |
| `wheel-up`, `wheel-down` | the wheel of the mouse was turned over it, where there is nothing to scroll |
| `change` | the player changed a value, with a field or with `toggle`, `set`, `step`, `drag` or `pull` |
| `open` | the window opened |
| `submit` | Enter |
| `cancel` | Esc |
| `up`, `down` | the arrows, in the field where the player writes |
| `next`, `previous` | Tab and Shift+Tab, in the main field of the client |

## The data

It is one tree, that the windows show and the scripts read: `own.saved.count` in one is the same in the other. The items of
a list are counted from 1 in a script, and from 0 in a path: `own.names.0` is `state.get("own.names")[1]`.

| Function | What it does |
|---|---|
| `state.get(path)` | a copy of what is there, or `nil` |
| `state.set(path, value)` | changes it. An addon only changes `own` |
| `state.watch(path, run)` | calls `run()` when it changes, or anything inside it. What `run` changes does not call it again |

| Path | What is there | Who reads it |
|---|---|---|
| `own` | what the addon keeps | the addon |
| `own.saved` | the same, and it is there the next time | the addon |
| `client.playing` | whether a character is in the game | everyone |
| `player` | the character: `level`, `experience`, `hit-points`, `mana`, `skills`... | `read.player` |
| `inventory` | what it wears: `neck`, `head`, `back`, `left-hand`, `torso`, `right-hand`, `finger`, `legs`, `hip` and `feet`, each with `id`, `amount`, `count` and `tier`; `nil` when there is nothing | `read.player` |
| `battle` | the lists of creatures, by number, as `battle.0`, and `battle.254` for the one of the party: `title`, `primary`, `party`, `filters` and `creatures`, each with `number`, `name`, `look`, `life` from 0 to 100, `mana` for the players in the party, `step`, which is `far` when what is left is not known, `frames`, `marks` and `state`: `near`, `away` or `pointed` | `read.player` |
| `fight` | how the character fights: `attacked` and `followed`, the `number` of a creature or `nil`; `chases`; `secure`; `mode`: `dove`, `white-hand`, `yellow-hand` or `red-fist`; `has-expert`, whether the world lets it choose the mode | `read.player` |
| `minimap` | the small map: `floor`, from 0, the highest, to 15; `marks`, those that are seen, each with `text`, `icon`, `new`, and `x` and `y` in its picture; `crosshair`, where the character is in it, with `x`, `y` and `dark`; `time`, how far the image of the day goes to the left | `read.player` |
| `pvp` | what fights between players cost: `open`, the fights that did not end; `skull`, `red`, `black` or `nil`, the `days` that it stays, and `next`, the one that comes; `times`, for a day, a week and a month, each with `name`, `filled` in pixels, `color` and `left`, the kills until the next skull; `blessed`: `grey`, `gold` or `green`; `blessings`, a text with their names, or `nil`; `adventurer`, whether it has the blessing of who begins | `read.player` |
| `guild` | `is-on`, whether the server has guilds, and `calls`, whether something waits for an answer. While the window of the guilds is open also `is-member`; `own`: `motto`, `gold`, `rank`, `title`, `joined` and `page`, with `name`, `leader`, `description`, `members`, `online`, `founded` and `emblem`; `ranks`, each with `number`, `place`, `name` and `members`; and the lists of the tab that is seen, as `members`, `guilds`, `events` or `news`, each with its `rows`, `page` and `pages` | `read.player` |
| `quests` | while the quest log is open: `rows`, the quests that are seen, each with `number`, `name`, `is-done`, `is-hidden` and `is-pinned`; `done` and `hidden`, how many there are; `name`, the quest that is chosen, and its `missions`, each with `number`, `name`, `is-done` and `text`; `mission`, the one that is chosen: `number`, `text` and `is-full`, whether no more fit at the side | `read.player` |
| `cyclopedia` | while it is open: `purse`: `gold`, `points`, `all-points`, `echoes` and `all-echoes`; `follows`, whether the creature that is seen stays at the side; `bestiary`: `place`: `classes`, `creatures` or `creature`, `page`, `pages`, and what is seen: `classes`, each with `name`, `creatures` and `known`; `creatures`, each with `number`, `name`, `look`, `is-known`, `is-done` and `step`; or `creature`, with its `name`, `kills`, `strength`, `elements`, `places` and `loot`; `items`: `number`, the one that is seen, and its `page`: `about`, `buyers` and `sellers`, each with `name`, `place` and `price`, `market`, `worth` and `grade`, from 0 to 5; `charms`: `kind`: `major` or `minor`, `free`, `has-limit`, `reset-price`, `cards`, each with `number`, `name`, `tier` and `percent`, and `chosen`, with the same and its `cost`, `price` and `creatures`; `slots`: the `major` and the `minor` charm of the creature that is seen; `bosstiary`: `page`, `pages` and `cards`, each with `number`, `name`, `look`, `is-known`, `rank`, `progress` and `follows`; `boss-slots`: `points`, `needed`, `bonus`, `next-bonus`, and `first`, `second` and `today`, each with the boss that is there; `atlas`, the map: `floor`, `is-below`, `here`, the area of the character, `speed`, `filters`, `names`, each with `number`, `name`, `state`, `x` and `y`, and `picked`, with its `kind` (`area`, `subarea` or `passage`), `area`, `percent`, `name`, `state`, `found`, `total`, `donation` and `places` | `read.player` |
| `bestiary-tracker` | `rows`, the creatures that stay at the side, each with `number`, `name`, `look` and `kills`, which has `done`, `is-done` and `parts` | `read.player` |
| `bosstiary-tracker` | the same for the bosses, each also with `wait`: `is-over` and `text`, when it has one | `read.player` |
| `boss-difficulty` | while it is asked how hard a fight will be: `name` and `look` of the boss, `leads`, whether the player is who chooses, `least`, `most` and `own-most`, `level`, `luck`, the lists of texts `against` and `rewards`, `team`, each with `place` and `name`, and the pictures `dragon` and `flames`: `left` and `right` | `read.player` |
| `boss-cooldowns` | `has-any` and `rows`, the bosses that have to be waited for, each with `number`, `name`, `look`, `left` and `waits` | `read.player` |
| `prey` | `money`, and `first`, `second` and `third`, each with `view` (`locked`, `current`, `list` or `any`), `caption`, `look`, `bonus`, `stars`, `time`, `percent`, `free`, `price`, `cells` and `names` | `read.player` |
| `kill-tracker` | `preys`, the ones of the character, each with `name`, `look`, `bonus`, `percent` and `renewal`; `bounty` and the list `week`, with `name`, `look`, `percent` and `state` | `read.player` |
| `task-board` | `purse`, with `bounty`, `hunting`, `soulseals` and `elite`; `bounties`, with `tasks`, `talisman` and `rerolls`; `places`, the creatures that are preferred or not; `week`, with `kills`, `deliveries`, `points` and `left`; and the list `offers` | `read.player` |
| `imbuing` | `kind` (`nothing`, `thing` or `scroll`), `name`, `thing`, `places`, `offers`, `ingredients`, `lasts`, `price` and `gold` | `read.player` |
| `forge` | `pages`, `purse`, `is-away`, `words`, `fusion`, `transfer`, `conversion` and `past`; what each of them takes has `amount` and `short` | `read.player` |
| `forge-result` | `work`, `worked`, `first`, `second`, `arrows`, `has-ended`, `button`, `gift` and `gift-words` | `read.player` |
| `wheel` | while it is open: `head`, `foot`, `pointed`, `chosen`, `drawing`, `summary` and `points` | `read.player` |
| `wheel-question`, `wheel-preset` | what is asked before something is lost, and the name of a preset | `read.player` |
| `proficiency` | `held`: how far the character is with the weapon in its hand; while the window is open also `weapon`, `levels`, `work`, `foot` and `things` | `read.player` |
| `perk-shape`, `perk-reshape`, `perk-options`, `proficiency-question` | the perk that is shaped, what it may become, and what is asked before something is spent or lost | `read.player` |
| `rewards`, `reward-question` | the daily rewards, the streak, what was taken before, and what is asked before one is taken | `read.player` |
| `reward-calendar` | the days of the calendar of the anniversary, with the gifts of each one | `read.player` |
| `highscores` | the page of the highscores that is seen: `page`, `pages`, `measure`: `level`, `points` or `score`, `made`, when it was made, and `rows`, each with `rank`, `name`, `vocation`, `world`, `level`, `title`, `points` and `is-own` | `read.player` |
| `vips` | the VIP list: `parts`, each with `title`, or `nil` for everyone together, and `rows`, each with `number`, `name`, `icon` and `state`, which is `online`, `offline`, `pending`, `training` or, for a moment, `lit` | `read.player` |
| `imbuement-tracker` | `rows`, each with `item`, its `slot` and its `places`, with `state` (`empty`, `gone`, `used` or `lasting`), `picture`, `left` and `hint` | `read.player` |
| `quest-tracker` | `rows`, the missions that stay at the side, each with `number`, `quest`, `name`, `text`, `is-done`, `is-pinned` and `is-new`, whether it changed a moment ago | `read.player` |
| `blessings` | what the server told about them when it was asked: `all`, each with `name`, `icon`, `charges` and `from-store`; `premium`, `status` and `promotion`; `costs`, what a death takes, each with `kind`, `first` and `second`; `past`, each with `at`, `text` and `kind`: `gain` or `loss` | `read.player` |
| `analysers` | what a hunt adds up. `hunt`: `time`, `raw`, `gained`, `loot`, `supplies`, `balance`, `damage`, `healing`, some with `...-for-an-hour`, and `killed` and `looted`, each with `name` and `count`; `loot` and `supplies`: `total`, `for-an-hour` and `items`; `damage` and `healing`: `total`, `for-a-second`, `most`, `record` and `kinds`; `received`: `total`, `most`, `kinds` and `sources`; `experience`: `gained`, `for-an-hour`, `missing` and `next-level`; `party`: `time`, `loot`, `supplies`, `balance` and `hunters`. An empty list is `nil` | `read.player` |
| `bot` | what plays by itself: `state`: `on`, `off`, `idle` when nothing of it is turned on, `died` or `lost` when it stopped because of that; `last`, what it did; `target`, the name of who is attacked; `hunt`, the route that it walks: `state`, or `nil` when it does not hunt, `point` and `count`, and `recording`; `details.problems`, a list of texts, or `nil` | `read.player` |
| `containers` | those that are open, by number, as `containers.0`: `name`, `items` with the same as in `inventory`, `page`, `pages` and `filters` | `read.player` |
| `chat.tabs` | the open channels: `id`, `kind`, `name`, `state`, `is-guild` and `has-visits` | `read.chat` |
| `chat.shown` | the `id` of the channel in front | `read.chat` |
| `chat.lines` | what was said in it: `number`, `text` and `color` | `read.chat` |
| `npc` | the talk with NPCs: `names`; `look`, of who talks, when it is only one; `words`, each with `text`, or `nil`; `lines`, as in the chat | `read.chat` |
| `shop` | what an NPC trades, in the side that is seen: `side`, `buy` or `sell`; `wares`, each with `number`, `fluid`, `name`, `price`, `weight` in ounces, `item` and `state`, which is `missing` when it cannot be traded; `currency-name`; `balance`, `cash` and `bank`. `nil` without a shop | `read.player` |
| `player-trade` | the trade with a player: `own` and `theirs`, each with `name` and `items`, as in `inventory` with `place`, and `nil` until it is offered; `state`: `waiting`, `offered` or `agreed`. `nil` without a trade | `read.player` |
| `stash` | what is in the stash while its window is open: `things`, each with `number`, `name`, `units`, `npc` and `market` for what one is worth, and `thing`, as in `inventory` | `read.player` |
| `locker` | the search in the locker: `things`, each with `number`, `name`, `tier` and `units`; `found` with `number`, `name`, `tier`, `stash` and `places`, each with `name` and `units`; `items`, the ones of the place that is seen, as in `inventory` | `read.player` |
| `market` | the market while it is open: `things`, as in `locker`; `money`; `sell` and `buy`, each with `offers`, which have `by` or `name`, `amount`, `price`, `total`, `time` and, in the history, `end`; `about` and `days`, the texts of what is chosen | `read.player` |
| `store` | the store while it is open: `mode`, which is `home`, `page` or `past`; `purse`, with `coins`, `transferable` and `tokens`; `cards`, each with `offer`, `name`, `mark` and `amounts`, which have `count` and `price`; `product`, what is seen of the chosen one. No addon can buy | `read.player` |
| `messages` | what is written over the map: `center`, `notice`, `private` and `status` | `read.chat` |

What there is in `player`. A `...-percent` goes from 0 to 100, and a `...-state` or `...-change` is a word, as `better`,
`worse` and `same`.

| In `player` | What is there |
|---|---|
| `level`, `experience`, `level-percent` | how far the character went |
| `rate.percent` | how much experience hunting gives |
| `hit-points`, `most-hit-points`, `hit-points-percent` | the life, and the whole of it |
| `mana`, `most-mana`, `mana-percent` | the same for the mana |
| `mana-shield`, `most-mana-shield` | the magic shield; `mana-shield` is `nil` without one |
| `soul`, `capacity`, `most-capacity`, `speed`, `base-speed` | numbers |
| `food`, `stamina`, `offline-training` | texts, as `12:40` |
| `conditions` | names of what the character is under, as `poisoned` and `hasted`. The text of each is `conditions.poisoned` in the languages |
| `skills` | `magic`, `fist`, `club`, `sword`, `axe`, `distance`, `shielding` and `fishing`, each with `level`, `base` and `percent` |
| `offence`, `defence`, `misc` | lists of what it does in a fight, each with `id`, `value` and `unit`; `nil` when there is nothing |

## Chat

They need the permission `act.chat`, and work once for each click or key.

| Function | What it does |
|---|---|
| `chat.say(text, voice)` | speaks in the channel in front; `voice` is `"say"`, `"whisper"` or `"yell"`, and can be left out |
| `chat.show(id)` | puts a channel in front |
| `chat.show_next()` | the next one |
| `chat.show_previous()` | the one before |
| `chat.close(id)` | closes a channel |
| `chat.clear(id)` | takes away what was written in it |
| `chat.edit_guild_message()` | asks for the message of the guild, in the window where it is written |
| `chat.open_private(name)` | opens a private conversation |
| `chat.say_to_npcs(text)` | says something to the NPCs that the character talks with |
| `chat.ask_channels()` | asks the server for the channels, in the window of the client |
| `chat.open_channel(number)` | opens one of them |

## The character

It needs the permission `act.player`, and works once for each click or key.

| Function | What it does |
|---|---|
| `game.stop()` | stops attacking, following and walking |
| `game.attack(number)` | attacks the creature with this `number`, as in `battle`. Without a number, it stops |
| `game.follow(number)` | the same to follow it. Who attacks does not follow |
| `game.invite_to_party(number)` | invites the player with this `number`. The server says whether each of these can be done |
| `game.join_party(number)` | joins the party of who invited the character |
| `game.revoke_invitation(number)` | takes the invitation back |
| `game.pass_leadership(number)` | makes a member the leader |
| `game.leave_party()` | leaves it |
| `game.share_experience(shares)` | whether the members share the experience, by the leader |
| `game.join_fight(number)` | takes the side of a player in a fight against others |
| `game.show_blessings()` | asks for the window about the blessings |
| `game.chase(chases)` | whether it goes after who it attacks |
| `game.fight_safely(safely)` | whether it only reaches the players that the mode allows |
| `game.fight_as(mode)` | one of the modes of `fight.mode` |
| `game.open_parent(number)` | shows, in the window of a container, the one that it is in. The numbers are those of `containers` |
| `game.turn_page(number, page)` | shows another page of a container |
| `game.filter_container(number, id)` | shows only one of the kinds in its `filters` |
| `game.sort_container(number, order, containers_first, nested)` | puts it in order by `"name"`, `"weight"`, `"time"` or `"amount"`, or by `"-name"` and the others for backwards |
| `game.scroll_map(x, y)` | moves the small map one step to the side: `-1`, `0` or `1` for each. With two zeros it goes back to the character |
| `game.zoom_map(steps)` | shows it twice as large at each step, or half with `-1` |
| `game.show_floor(floor)` | shows another floor on it |
| `game.leave_npcs()` | ends the talks with NPCs |
| `game.inspect_in_shop(number, fluid)` | opens the window with everything about it |
| `game.look_in_shop(number, fluid)` | looks at something of `shop`. `fluid` is what it is full of, and can be left out |
| `game.buy(number, amount, how)` | buys from the NPC, up to 10000. In `how`, which can be left out: `fluid`, `ignores_capacity` and `in_bags` |
| `game.sell(number, amount, how)` | sells to it. In `how`: `fluid` and `keeps_worn`, which does not sell what the character wears |
| `game.inspect_in_trade(theirs, place)` | opens the window with everything about it |
| `game.look_in_trade(theirs, place)` | looks at something of the trade with a player, by its `place`; `theirs` is whether the other one gives it |
| `game.reject_trade()` | gives up that trade. Only the player accepts one |
| `game.loot_nearby()` | loots the corpses around the character |
| `game.reset_analyser(name)` | forgets what one of them added up: `"hunt"`, `"loot"`, `"supplies"`, `"impact"`, `"received"` or `"experience"` |
| `game.forget_records()` | forgets the greatest hit and the greatest healing of the character |
| `game.reset_party_hunt()` | begins the hunt of the party again, by the leader, or forgets the last one of a party that the character left |
| `game.price_by_leader(by_leader)` | whether the prices of the leader count in the hunt of the party, and not the ones of the market |
| `game.distribute_container(number, nested)` | sends what is inside to the containers that the player chose for each kind of thing |

## The rest

`print(...)` writes in the terminal of the client. The libraries of Luau are there (`string`, `table`, `math` and the
others), without `require`, `loadstring`, `getfenv`, `setfenv` and `collectgarbage`.

There are no functions for the time, keys, sounds or files yet.
