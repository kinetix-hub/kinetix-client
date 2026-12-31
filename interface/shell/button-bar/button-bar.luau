-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local bar = ui.window("button-bar")

local function manage()
    state.set("options.page", "buttons")
    ui.window("options"):open()
end

bar:on("click", ".chosen > .tool", function(event)
    if event.item.name == "manage" then
        manage()
    else
        client.act(event.item.name)
    end
end)

bar:on("right-click", ".chosen", function()
    ui.menu({ { id = "manage", tr = "button-bar.name.manage" } }, manage)
end)

bar:on("click", ".options", function()
    client.act("options")
end)

bar:on("click", ".leave", function()
    client.act("leave")
end)
