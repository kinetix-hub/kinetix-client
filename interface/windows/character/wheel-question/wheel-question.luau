-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("wheel-question")

window:on("submit", "*", function()
    state.set("wheel-choice.answer", state.get("wheel-question.answers")[1].name)
end)

window:on("cancel", "*", function()
    local answers = state.get("wheel-question.answers")
    state.set("wheel-choice.answer", answers[#answers].name)
end)
