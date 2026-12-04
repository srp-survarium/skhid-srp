package survarium.controls
{
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import survarium.data.LocalizationData;

   // The performance readout (exe patch 285, Settings > Graphics "Performance readout";
   // docs/notes/perf-readout.md): under the fps and ping line, each second, the frame rate, the frame
   // time and the second's worst frame, how busy the render and the game threads were, how long the
   // render waited for the GPU, the video memory used of Windows' budget (when Windows tells it), and
   // what limits the frame rate. Texts are the dictionary's (st_srp_hud_perf_*), the numbers the exe's.
   // Not clickable; hidden until the exe sends a second, and again when it says so.
   public class PerfReadout extends Sprite
   {
      protected static const TEXT_SIZE:Number = 15;

      protected static const PADDING:Number = 6;

      protected static const TEXT:uint = 0xFFFFFF;

      // The limit's line, so it is the one read first.
      protected static const LIMIT:uint = 0xFFD24D;

      // The exe's codes of the limit (perf_readout.rs Limit::hud), 1 up.
      protected static const LIMITS:Array = ["st_srp_hud_perf_limit_cap","st_srp_hud_perf_limit_memory",
         "st_srp_hud_perf_limit_gpu","st_srp_hud_perf_limit_gpu_vsync","st_srp_hud_perf_limit_game",
         "st_srp_hud_perf_limit_render","st_srp_hud_perf_limit_none"];

      protected var _field:TextField;

      public function PerfReadout()
      {
         super();
         mouseEnabled = false;
         mouseChildren = false;
         visible = false;
         // DefaultLabel3's embedded font, as VoiceSpeakers takes it
         var source:TextField = new DefaultLabel3().textField;
         var format:TextFormat = source.length > 0 ? source.getTextFormat() : source.defaultTextFormat;
         format.size = TEXT_SIZE;
         format.color = TEXT;
         format.align = "left";
         format.leading = 1;
         _field = new TextField();
         this._field.embedFonts = source.embedFonts;
         this._field.defaultTextFormat = format;
         this._field.selectable = false;
         this._field.mouseEnabled = false;
         this._field.multiline = true;
         this._field.wordWrap = false;
         this._field.autoSize = TextFieldAutoSize.LEFT;
         this._field.x = this._field.y = PADDING;
         addChild(this._field);
      }

      // values: fps, the frame time in tenths of a ms, the worst frame in ms, render %, game %, GPU wait %,
      // the limit's code, then, when known, the video memory used and its budget in MiB; none: hidden.
      public function update(values:Array) : void
      {
         if(values.length < 7)
         {
            visible = false;
            return;
         }
         var lines:Array = [LocalizationData.format("st_srp_hud_perf_frame",values[0],tenths(values[1]),values[2]),
            LocalizationData.format("st_srp_hud_perf_cpu",values[3],values[4]),
            values.length >= 9 && values[8] > 0
               ? LocalizationData.format("st_srp_hud_perf_gpu_memory",values[5],gigabytes(values[7]),gigabytes(values[8]))
               : LocalizationData.format("st_srp_hud_perf_gpu",values[5])];
         var code:uint = values[6];
         var limit:String = LocalizationData.getName(LIMITS[code >= 1 && code <= LIMITS.length ? code - 1 : LIMITS.length - 1]);
         this._field.text = lines.join("\n") + "\n" + limit;
         var start:int = this._field.text.length - limit.length;
         var format:TextFormat = this._field.getTextFormat(start,this._field.text.length);
         format.color = LIMIT;
         this._field.setTextFormat(format,start,this._field.text.length);
         graphics.clear();
         graphics.beginFill(0x000000,0.5);
         graphics.drawRect(0,0,this._field.width + 2 * PADDING,this._field.height + 2 * PADDING);
         graphics.endFill();
         visible = true;
      }

      // What it shows now.
      public function get text() : String
      {
         return this._field.text;
      }

      protected static function tenths(value:uint) : String
      {
         return (value / 10).toFixed(1);
      }

      protected static function gigabytes(mib:uint) : String
      {
         return (mib / 1024).toFixed(1);
      }
   }
}
