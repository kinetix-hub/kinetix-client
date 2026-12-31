-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("spell-list")

local VOCATIONS = { "knight", "paladin", "sorcerer", "druid", "monk" }
local KINDS = { "attack", "healing", "support" }
-- These are off until the player turns them on.
local ONLY = { ["own-vocation"] = true, ["own-level"] = true, learnt = true }

local function path(name)
    return "layout.spell-list.turned." .. name
end

local function is_on(name)
    return (state.get(path(name)) == true) == (ONLY[name] == true)
end

local function set_on(name, on)
    state.set(path(name), on == (ONLY[name] == true))
end

local function are_all_on(names)
    for _, name in names do
        if not is_on(name) then
            return false
        end
    end
    return true
end

local ALL = { ["all-vocations"] = VOCATIONS, ["all-groups"] = KINDS }

local function choose(id)
    local group = ALL[id]
    if not group then
        set_on(id, not is_on(id))
        return
    end
    local on = not are_all_on(group)
    for _, name in group do
        set_on(name, on)
    end
end

-- ASSUMED(15.40): the order and the lines between them. The official client makes this menu out of its files.
local function open_menu()
    local entries = {}
    local function add(names)
        if #entries > 0 then
            table.insert(entries, "-")
        end
        for _, name in names do
            local checked = if ALL[name] then are_all_on(ALL[name]) else is_on(name)
            table.insert(entries, { id = name, tr = "spell-list.menu." .. name, checked = checked })
        end
    end
    add({ "all-vocations", "own-vocation", table.unpack(VOCATIONS) })
    add({ "all-groups", table.unpack(KINDS) })
    add({ "instant", "rune" })
    add({ "free", "premium" })
    add({ "own-level", "learnt" })
    ui.menu(entries, choose)
end

window:on("click", ".menu", open_menu)
window:on("right-click", ".content", open_menu)

local function move(step)
    local rows = state.get("spell-list.rows") or {}
    local chosen = state.get("spell-list.chosen")
    for place, row in rows do
        if row.number == chosen then
            local next = rows[place + step]
            if next then
                state.set("spell-list.chosen", next.number)
            end
            return
        end
    end
end

window:on("up", "search", function()
    move(-1)
end)
window:on("down", "search", function()
    move(1)
end)
