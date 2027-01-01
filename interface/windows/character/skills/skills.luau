-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local skills = ui.window("skills")

local BARS = {
    "level", "stamina", "offline-training", "magic", "fist", "club", "sword", "axe", "distance", "shielding", "fishing",
}
local GROUPS = { "offence", "defence", "misc" }

local function path(name)
    return "layout.skills.hidden." .. name
end

local function is_shown(name)
    return not state.get(path(name))
end

local function are_all_shown()
    for _, name in BARS do
        if not is_shown(name) then
            return false
        end
    end
    return true
end

local function choose(id)
    if id ~= "all" then
        state.set(path(id), is_shown(id))
        return
    end
    local hides = are_all_shown()
    for _, name in BARS do
        state.set(path(name), hides)
    end
end

local function open_menu()
    local entries = { { id = "all", tr = "skills.menu.all", checked = are_all_shown() }, "-" }
    for _, name in GROUPS do
        table.insert(entries, { id = name, tr = "skills.menu." .. name, checked = is_shown(name) })
    end
    table.insert(entries, "-")
    for _, name in BARS do
        table.insert(entries, { id = name, tr = "skills." .. name, checked = is_shown(name) })
    end
    ui.menu(entries, choose)
end

skills:on("click", ".add", function()
    state.set("cyclopedia-choice.character-page", "general")
    state.set("cyclopedia-choice.tab", "character")
    ui.window("cyclopedia"):open()
end)
skills:on("click", ".menu", open_menu)
skills:on("right-click", ".content", open_menu)
