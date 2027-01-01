-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("depot-search")

local function path(name)
    return "locker-choice." .. name
end

-- A weapon is for one hand or for both.
window:on("click", ".one", function()
    state.set(path("two-handed"), false)
end)

window:on("click", ".two", function()
    state.set(path("one-handed"), false)
end)

window:on("click", ".refresh", game.open_search)
window:on("click", ".up", game.open_search)
window:on("click", ".show", game.search_locker)
window:on("double-click", ".thing", game.search_locker)
window:on("click", ".take", game.take_found)

window:on("submit", "input", function()
    if state.get(path("chosen")) then
        game.search_locker()
    end
end)

window:on("click", ".of-stash", function()
    game.take_from_stash(state.get("locker.found").number)
end)

window:on("click", ".retrieve", function()
    game.take_from_stash(state.get("locker.found").number, true)
end)
