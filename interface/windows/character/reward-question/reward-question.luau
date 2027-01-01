-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("reward-question")

window:on("click", ".leave", function()
    window:close()
end)

window:on("cancel", "*", function()
    window:close()
end)

window:on("submit", "*", function()
    if state.get("reward-question.answers") == "ok" then
        window:close()
    else
        state.set("reward-choice.agreed", true)
    end
end)
