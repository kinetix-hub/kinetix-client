-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local options = ui.window("options")

-- What the player had before opening or since the last "Apply"; "Cancel" goes back to it.
local saved = state.get("options")

options:on("open", "*", function()
    saved = state.get("options")
end)

-- Which entry of the menu has each page.
local GROUPS = {
    controls = "controls",
    hotkeys = "controls",
    ["button-hotkeys"] = "controls",
    ["custom-hotkeys"] = "controls",
    interface = "interface",
    hud = "interface",
    log = "interface",
    ["over-map"] = "interface",
    ["action-bars"] = "interface",
    buttons = "interface",
    graphics = "graphics",
    effects = "graphics",
    sound = "sound",
    ["battle-sounds"] = "sound",
    ["ui-sounds"] = "sound",
    other = "other",
    gameplay = "other",
    help = "other",
}
-- Pages that are also there without the advanced ones. A key opens the one with the actions of the player.
local COMMON = { hotkeys = true, ["custom-hotkeys"] = true, buttons = true, help = true, addons = true }

local function show_group()
    local page = state.get("options.page")
    state.set("options.group", GROUPS[page] or page)
    state.set("options.has-keys", page == "hotkeys" or page == "button-hotkeys" or page == "custom-hotkeys")
end

local function show_menu()
    local page = state.get("options.page")
    if state.get("options.advanced") then
        if page == "basic" then
            state.set("options.page", "controls")
        end
    elseif not COMMON[page] then
        state.set("options.page", "basic")
    end
    show_group()
end

-- The keys of a computer wait 250 ms or more. With less, one press may walk two steps.
local function warn_of_delay()
    local keyboard = state.get("options.keyboard")
    local warning
    if not keyboard["default-delay"] and keyboard.delay < 50 then
        warning = "very-short"
    elseif not keyboard["default-delay"] and keyboard.delay < 250 then
        warning = "short"
    end
    state.set("options.keyboard.warning", warning or "none")
end

state.watch("options.page", show_group)
state.watch("options.advanced", show_menu)
state.watch("options.keyboard", warn_of_delay)
show_menu()

-- The marked bars lose their actions only now, and cannot have them back.
local function clear_bars()
    for place, side in state.get("options.action-bars") or {} do
        for number, bar in side.bars do
            if bar.clear then
                game.clear_bar(bar.bar)
                state.set(`options.action-bars.{place - 1}.bars.{number - 1}.clear`, false)
            end
        end
    end
end

local function keep()
    clear_bars()
    game.change_hotkeys("keep")
    saved = state.get("options")
end

local function restore(values)
    local page = state.get("options.page")
    -- The bars are of the character, who may be another since then.
    local bars = values["action-bars"] or state.get("options.action-bars")
    state.set("options", values)
    state.set("options.action-bars", bars)
    state.set("options.page", page)
    show_menu()
end

options:on("change", "#language", function()
    client.set_language(state.get("options.language"))
end)

-- Addons are turned on and off at once. What one asks for is shown before it starts.
options:on("click", ".turn-on", function(event)
    if event.item.asks then
        state.set("addon-request", event.item)
        ui.window("addon-request"):open()
    else
        client.turn_addon(event.item.id, true)
    end
end)

options:on("click", ".turn-off", function(event)
    client.turn_addon(event.item.id, false)
end)

options:on("click", ".open-addon", function(event)
    client.open_addon(event.item.id)
end)

options:on("click", "#addon-gallery-button", function()
    ui.window("addon-gallery"):open()
end)

options:on("click", "#addon-folder", function()
    client.open_addon_folder()
end)

-- The buttons below the inventory. A quick second click on one sends it to the other list, as the button beside it does.
local function send_button(from, to, chosen)
    local name = state.get(`options.button-bar.{chosen}`)
    local lists = state.get("options.button-bar")
    local place = table.find(lists[from], name)
    if place then
        table.remove(lists[from], place)
        table.insert(lists[to], name)
        lists[chosen] = nil
        state.set("options.button-bar", lists)
    end
end

local function hide_button()
    send_button("shown", "hidden", "chosen")
end

local function show_button()
    send_button("hidden", "shown", "chosen-hidden")
end

local function move_button(steps)
    local shown = state.get("options.button-bar.shown")
    local place = table.find(shown, state.get("options.button-bar.chosen"))
    if place and shown[place + steps] then
        shown[place], shown[place + steps] = shown[place + steps], shown[place]
        state.set("options.button-bar.shown", shown)
    end
end

-- The first one cannot go up, nor the last one down.
local function show_moves()
    local shown = state.get("options.button-bar.shown") or {}
    local place = table.find(shown, state.get("options.button-bar.chosen") or "")
    state.set("options.button-bar.can-go-up", place ~= nil and place > 1)
    state.set("options.button-bar.can-go-down", place ~= nil and place < #shown)
end

state.watch("options.button-bar.chosen", show_moves)
state.watch("options.button-bar.shown", show_moves)
show_moves()

options:on("click", "#hide-button", hide_button)
options:on("double-click", "#shown-buttons table-row", hide_button)
options:on("click", "#show-button", show_button)
options:on("double-click", "#hidden-buttons table-row", show_button)
options:on("click", "#button-up", function()
    move_button(-1)
end)
options:on("click", "#button-down", function()
    move_button(1)
end)

for _, page in { "manual", "faq" } do
    options:on("click", `#{page}`, function()
        client.open_link(page)
    end)
end

options:on("click", "#apply", keep)

options:on("click", "#ok", function()
    keep()
    options:close()
end)

local function give_up()
    game.change_hotkeys("restore")
    restore(saved)
    client.set_language(saved.language)
    options:close()
end

options:on("click", "#cancel", give_up)
options:on("cancel", "*", give_up)

for id, step in {
    [".edit-first"] = "edit-first",
    [".edit-second"] = "edit-second",
    [".edit-action"] = "edit-action",
} do
    options:on("click", id, function()
        game.change_hotkeys(step)
    end)
end

for _, step in { "add", "copy", "rename" } do
    options:on("click", `#{step}-preset`, function()
        local text = if step == "add" then "" else state.get("hotkeys.preset")
        state.set("hotkeys.naming", { step = step, text = text, wrong = false })
        ui.window("preset-name"):open()
    end)
end

options:on("click", "#remove-preset", function()
    ui.window("remove-preset"):open()
end)

options:on("click", "#new-action", function()
    ui.menu({
        { id = "new-spell", tr = "actions.menu.spell" },
        { id = "new-object", tr = "actions.menu.object" },
        { id = "new-text", tr = "actions.menu.text" },
    }, game.change_hotkeys)
end)

options:on("click", "#reset", function()
    local page = state.get("options.page")
    if state.get("options.has-keys") then
        game.change_hotkeys("reset")
        return
    end
    restore(state.get("defaults"))
    client.set_language(state.get("options.language"))
end)
