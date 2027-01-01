-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local characters = ui.window("characters")

local function before(one, other, key)
    local left, right = one[key], other[key]
    if left == right then
        return one.name < other.name
    end
    return left < right
end

-- Which characters are in the table, and in which order.
local function fill()
    local key, down = state.get("characters.sort"), state.get("characters.descending")
    local rows, chosen = {}, state.get("characters.chosen")
    for _, one in state.get("account.characters") or {} do
        if state.get("characters.show-hidden") or not one.hidden then
            table.insert(rows, one)
        end
    end
    table.sort(rows, function(one, other)
        if down then
            one, other = other, one
        end
        return before(one, other, key)
    end)
    local is_there = false
    for _, one in rows do
        is_there = is_there or one.name == chosen
    end
    state.set("characters.rows", rows)
    state.set("characters.arrows", { [key] = if down then "down" else "up" })
    if not is_there then
        state.set("characters.chosen", if rows[1] then rows[1].name else nil)
    end
end

local function move(by)
    local rows = state.get("characters.rows") or {}
    for index, one in rows do
        if one.name == state.get("characters.chosen") then
            local other = rows[math.clamp(index + by, 1, #rows)]
            state.set("characters.chosen", other.name)
            return
        end
    end
end

local function play()
    local chosen = state.get("characters.chosen")
    if chosen then
        client.play(chosen)
    end
end

characters:on("open", "*", fill)
characters:on("change", "checkbox", fill)

characters:on("click", "table-title", function(event)
    if state.get("characters.sort") == event.id then
        state.set("characters.descending", not state.get("characters.descending"))
    else
        state.set("characters.sort", event.id)
        state.set("characters.descending", false)
    end
    fill()
end)

characters:on("click", "table-row", function(event)
    state.set("characters.chosen", event.item.name)
end)

characters:on("up", "*", function()
    move(-1)
end)

characters:on("down", "*", function()
    move(1)
end)

characters:on("double-click", "table-row", play)
characters:on("submit", "*", play)
characters:on("click", "#ok", play)
characters:on("cancel", "*", client.log_out)
characters:on("click", "#cancel", client.log_out)

for _, page in { "create-character", "manage-account", "get-premium" } do
    characters:on("click", `#{page}`, function()
        client.open_link(page)
    end)
end
