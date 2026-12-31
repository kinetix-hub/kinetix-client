-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("battle")
local naming = ui.window("battle-name")

local FILTERS = {
    "players", "knights", "paladins", "druids", "sorcerers", "monks", "summons",
    "npcs", "monsters", "non-skulled", "party", "own-guild",
}
local ORDERS = { "age", "-age", "distance", "-distance", "health", "-health", "name", "-name" }

local function path(number, name)
    return "layout.battle.lists." .. string.format("%d", number) .. "." .. name
end

local function toggle(where)
    state.set(where, state.get(where) ~= true)
end

local function entries_of(list)
    local entries = { { id = "name:", tr = "battle.menu.name" } }
    if not list.primary then
        table.insert(entries, { id = "primary:", tr = "battle.menu.primary" })
    end
    table.insert(entries, "-")
    for _, name in FILTERS do
        local hidden = state.get(path(list.number, "hidden." .. name)) == true
        table.insert(entries, { id = "filter:" .. name, tr = "battle." .. name, checked = not hidden })
    end
    table.insert(entries, "-")
    local chosen = state.get(path(list.number, "sort"))
    for _, order in ORDERS do
        local name = order:gsub("^-", "")
        local text = "battle.menu.by-" .. name .. (name == order and "" or "-backwards")
        table.insert(entries, { id = "sort:" .. order, tr = text, checked = order == chosen })
    end
    return entries
end

local function open_menu(list)
    ui.menu(entries_of(list), function(id)
        local action, value = id:match("^(%a+):(.*)$")
        if action == "name" then
            local name = state.get(path(list.number, "name")) or ""
            state.set("battle-name", { number = list.number, text = name })
            naming:open()
        elseif action == "primary" then
            state.set("layout.battle.primary", list.number)
        elseif action == "filter" then
            toggle(path(list.number, "hidden." .. value))
        elseif action == "sort" and value ~= state.get(path(list.number, "sort")) then
            -- Who is equal by the new one stays as in the one before.
            state.set(path(list.number, "before"), state.get(path(list.number, "sort")))
            state.set(path(list.number, "sort"), value)
        end
    end)
end

window:on("click", ".menu", function(event)
    open_menu(event.item)
end)

-- Each creature has its own menu, which the client opens. What is asked for first is told first.
local is_on_creature = false

window:on("right-click", ".creature", function()
    is_on_creature = true
end)

window:on("right-click", ".content", function(event)
    if not is_on_creature then
        open_menu(event.item)
    end
    is_on_creature = false
end)

window:on("click", ".add", function()
    state.set("layout.battle.more", true)
end)

window:on("click", ".expand", function(event)
    toggle(path(event.item.number, "filters"))
end)

window:on("click", ".filter", function(event)
    toggle(path(event.item.list, "hidden." .. event.item.name))
end)

local function rename()
    local number = state.get("battle-name.number")
    if number and state.get(path(number, "open")) then
        state.set(path(number, "name"), state.get("battle-name.text") or "")
    end
    naming:close()
end

naming:on("click", "#ok", rename)
naming:on("submit", "#name", rename)
naming:on("click", "#cancel", function()
    naming:close()
end)
