-- Yazi 26.9.1. Pass the path as a single argument, including leading dashes.
local M = {}

function M:peek(job)
    local width = math.min(512, math.max(8, job.area.w - 4))
    local height = math.min(160, math.max(2, job.area.h - 8))
    local result, err = Command("scipeek")
        :arg({ "--color", "--width", tostring(width), "--height", tostring(height),
               "--", tostring(job.file.path) })
        :output()
    local text
    if not result then
        text = "SciPeek could not start. Check PATH. " .. tostring(err)
    elseif result.status.success then
        text = result.stdout
    else
        text = result.stderr
    end
    ya.preview_widget(job, ui.Text.parse(text):area(job.area))
end

function M:seek() end

return M
