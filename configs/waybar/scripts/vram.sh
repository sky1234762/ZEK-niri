#!/usr/bin/env bash
# 优先显示独显。核显的显存池独立计量，回退时明确标注来源。
export LC_ALL=C
report() {
    local label=$1 gpu=$2 used=$3 total=$4 unit=$5
    [[ $used =~ ^[0-9]+$ && $total =~ ^[0-9]+$ ]] || return 1
    (( total > 0 && used <= total )) || return 1
    printf '{"text":"%s %d%%","tooltip":"%s 显存 %d / %d MiB"}\n' \
        "$label" "$(( (used * 100 + total / 2) / total ))" \
        "$gpu" "$((used / unit))" "$((total / unit))"
}

if stats=$(timeout 2s nvidia-smi -i 0 --query-gpu=memory.used,memory.total --format=csv,noheader,nounits 2>/dev/null); then
    IFS=', ' read -r used total <<< "$stats"
    report VRAM NVIDIA "$used" "$total" 1 && exit 0
fi

for dev in /sys/class/drm/card[0-9]*/device; do
    [[ -r $dev/mem_info_vram_used && -r $dev/mem_info_vram_total ]] || continue
    report 核显VRAM AMD "$(<"$dev/mem_info_vram_used")" "$(<"$dev/mem_info_vram_total")" 1048576 && exit 0
done
printf '%s\n' '{"text":"VRAM --%","tooltip":"无法读取显存用量"}'
