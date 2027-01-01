-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("prey-question")

window:on("click", "#no", function()
    window:close()
end)

window:on("click", "#ok", function()
    window:close()
end)

window:on("cancel", "*", function()
    window:close()
end)

window:on("submit", "*", function()
    if state.get("prey-question.can-be-done") then
        state.set("prey-choice.agreed", true)
    else
        window:close()
    end
end)
