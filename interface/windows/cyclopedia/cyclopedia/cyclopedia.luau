-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("cyclopedia")

window:on("click", "#tracker", function()
    client.act("bestiary-tracker")
end)

window:on("click", "#close", function()
    window:close()
end)

window:on("submit", "#bestiary-search", function()
    state.set("cyclopedia-choice.find", true)
end)
