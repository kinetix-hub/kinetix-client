-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("vip-list")

local function add_common(entries)
    table.insert(entries, { id = "add:vip", tr = "vips.menu.add" })
    table.insert(entries, { id = "add:group", tr = "vips.menu.add-group" })
end

local function add_sorting(entries)
    local hides = state.get("layout.vips.hides-away") == true
    local groups = state.get("layout.vips.shows-groups") == true
    table.insert(entries, "-")
    table.insert(entries, { id = "sort:name", tr = "vips.menu.by-name" })
    table.insert(entries, { id = "sort:type", tr = "vips.menu.by-type" })
    table.insert(entries, { id = "sort:status", tr = "vips.menu.by-status" })
    table.insert(entries, { id = "turn:hides-away", tr = if hides then "vips.menu.show-away" else "vips.menu.hide-away" })
    table.insert(entries, { id = "turn:shows-groups", tr = if groups then "vips.menu.hide-groups" else "vips.menu.show-groups" })
end

local function open_menu(entries, number, name)
    ui.menu(entries, function(id)
        local action, value = id:match("^(%a[%a-]*):(.*)$")
        if action == "turn" then
            local path = "layout.vips." .. value
            state.set(path, state.get(path) ~= true)
        elseif action == "message" then
            chat.open_private(name)
        else
            state.set("vip-choice." .. action, if value == "" then number else value)
        end
    end)
end

local function open_list_menu()
    local entries = {}
    add_common(entries)
    add_sorting(entries)
    open_menu(entries)
end

window:on("click", ".menu", open_list_menu)

-- What is asked for first is told first: a name or a group, and then what is around it.
local is_taken = false

window:on("right-click", ".vip", function(event)
    is_taken = true
    local vip = event.item
    local entries = {
        { id = "edit:", tr = "vips.menu.edit", name = vip.name },
        { id = "remove:", tr = "vips.menu.remove", name = vip.name },
    }
    if vip["is-online"] then
        table.insert(entries, { id = "message:", tr = "context-menu.message-to", name = vip.name })
    end
    add_common(entries)
    add_sorting(entries)
    table.insert(entries, "-")
    table.insert(entries, { id = "copy:", tr = "context-menu.copy-name" })
    open_menu(entries, vip.number, vip.name)
end)

window:on("right-click", ".group", function(event)
    is_taken = true
    local part = event.item
    local entries = {}
    if part.own then
        table.insert(entries, { id = "name-group:", tr = "vips.menu.name-group", name = part.title })
        table.insert(entries, { id = "remove-group:", tr = "vips.menu.remove-group", name = part.title })
    end
    add_common(entries)
    add_sorting(entries)
    open_menu(entries, part.own)
end)

window:on("right-click", ".content", function()
    if not is_taken then
        open_list_menu()
    end
    is_taken = false
end)

window:on("double-click", ".vip", function(event)
    chat.open_private(event.item.name)
end)
