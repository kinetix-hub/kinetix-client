-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("proficiency")

window:on("submit", "*", function()
    state.set("proficiency-choice.act", "ok")
end)

window:on("cancel", "*", function()
    state.set("proficiency-choice.act", "close")
end)
