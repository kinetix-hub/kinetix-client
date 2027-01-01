-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("proficiency-question")

window:on("submit", "*", function()
    state.set("proficiency-choice.answer", "yes")
end)

window:on("cancel", "*", function()
    state.set("proficiency-choice.answer", "no")
end)
