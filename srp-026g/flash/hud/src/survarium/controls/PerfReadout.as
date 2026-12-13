package survarium.controls
{
   import flash.display.Graphics;
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import survarium.data.LocalizationData;

   // The performance readout (exe patch 285, Settings > Graphics "Performance readout";
   // docs/notes/perf-readout.md): under the fps and ping line, each second, the frame rate, the frame
   // time and the second's worst frame, how busy the render and the game threads were, how long the
   // render waited for the GPU and in Present, the video memory used of Windows' budget (when Windows tells it), and
   // what limits the frame rate; then the last 60 seconds: the worst of them in the same words (a picture
   // taken after a drop still names its cause) and a graph, a bar a second, its height the second's worst
   // frame on a fixed scale (lines at 16.7 and 33.3 ms, clamped at 50), its colour the second's limit
   // (GPU, CPU, or neither). Texts are the dictionary's (st_srp_hud_perf_*), the numbers the exe's.
   // Drawn at each second only; not clickable; hidden until the exe sends a second, and again (its
   // seconds forgotten) when it says so.
   public class PerfReadout extends Sprite
   {
      protected static const TEXT_SIZE:Number = 15;

      protected static const LABEL_SIZE:Number = 12;

      protected static const PADDING:Number = 6;

      protected static const TEXT:uint = 0xFFFFFF;

      // The limit's line, so it is the one read first.
      protected static const LIMIT:uint = 0xFFD24D;

      // The worst second's line.
      protected static const WORST:uint = 0xFFB070;

      // The exe's codes of the limit (perf_readout.rs Limit::hud), 1 up.
      protected static const LIMITS:Array = ["st_srp_hud_perf_limit_cap","st_srp_hud_perf_limit_memory",
         "st_srp_hud_perf_limit_gpu","st_srp_hud_perf_limit_gpu_vsync","st_srp_hud_perf_limit_game",
         "st_srp_hud_perf_limit_render","st_srp_hud_perf_limit_none","st_srp_hud_perf_limit_vsync",
         "st_srp_hud_perf_limit_outside"];

      // "none": the code of a limit this movie does not know.
      protected static const NONE:uint = 7;

      // A bar's colour by the limit's code (1 up): the GPU's for video memory, GPU and GPU or vsync, the
      // CPU's for the game and render threads, a neutral one for the frame rate limits (the Settings', vsync,
      // one outside the game) and none.
      protected static const GPU:uint = 0x5AA9FF;

      protected static const CPU:uint = 0xFF7A45;

      protected static const NEITHER:uint = 0x9A9A9A;

      protected static const COLOURS:Array = [NEITHER,GPU,GPU,GPU,CPU,CPU,NEITHER,NEITHER,NEITHER];

      // The graph: SECONDS bars of BAR px, SCALE_MS at its top, a px a ms.
      public static const SECONDS:int = 60;

      protected static const BAR:Number = 4;

      protected static const SCALE_MS:Number = 50;

      protected static const LINES_MS:Array = [1000 / 60,1000 / 30];

      protected var _field:TextField;

      protected var _graph:Sprite;

      protected var _labels:Array;

      // The seconds kept, a ring: each one's worst frame (ms), fps and limit's code; the next slot, how many.
      protected var _worst:Vector.<uint> = new Vector.<uint>(SECONDS,true);

      protected var _fps:Vector.<uint> = new Vector.<uint>(SECONDS,true);

      protected var _limit:Vector.<uint> = new Vector.<uint>(SECONDS,true);

      protected var _next:int = 0;

      protected var _count:int = 0;

      public function PerfReadout()
      {
         super();
         mouseEnabled = false;
         mouseChildren = false;
         visible = false;
         _field = field(TEXT_SIZE);
         this._field.multiline = true;
         this._field.x = this._field.y = PADDING;
         addChild(this._field);
         _graph = new Sprite();
         addChild(this._graph);
         _labels = [];
         for(var i:int = 0; i < LINES_MS.length; i++)
         {
            var label:TextField = field(LABEL_SIZE);
            label.alpha = 0.7;
            this._labels.push(label);
            this._graph.addChild(label);
         }
      }

      // DefaultLabel3's embedded font, as VoiceSpeakers takes it.
      protected static function field(size:Number) : TextField
      {
         var source:TextField = new DefaultLabel3().textField;
         var format:TextFormat = source.length > 0 ? source.getTextFormat() : source.defaultTextFormat;
         format.size = size;
         format.color = TEXT;
         format.align = "left";
         format.leading = 1;
         var made:TextField = new TextField();
         made.embedFonts = source.embedFonts;
         made.defaultTextFormat = format;
         made.selectable = false;
         made.mouseEnabled = false;
         made.wordWrap = false;
         made.autoSize = TextFieldAutoSize.LEFT;
         return made;
      }

      // values: fps, the frame time in tenths of a ms, the worst frame in ms, render %, game %, GPU wait %,
      // in Present %, the limit's code, then, when known, the video memory used and its budget in MiB; none:
      // hidden and the seconds forgotten.
      public function update(values:Array) : void
      {
         if(values.length < 8)
         {
            visible = false;
            _count = 0;
            _next = 0;
            return;
         }
         var code:uint = values[7] >= 1 && values[7] <= LIMITS.length ? values[7] : NONE;
         this._worst[this._next] = values[2];
         this._fps[this._next] = values[0];
         this._limit[this._next] = code;
         _next = (this._next + 1) % SECONDS;
         _count = Math.min(this._count + 1,SECONDS);
         var lines:Array = [LocalizationData.format("st_srp_hud_perf_frame",values[0],tenths(values[1]),values[2]),
            LocalizationData.format("st_srp_hud_perf_cpu",values[3],values[4]),
            LocalizationData.format("st_srp_hud_perf_gpu",values[5],values[6])];
         if(values.length >= 10 && values[9] > 0)
         {
            lines.push(LocalizationData.format("st_srp_hud_perf_memory",gigabytes(values[8]),gigabytes(values[9])));
         }
         var live:String = lines.join("\n") + "\n";
         var limit:String = limitText(code);
         var worst:int = this.worstSlot();
         var history:String = LocalizationData.format("st_srp_hud_perf_worst",this._fps[worst],this._worst[worst],SECONDS)
            + "\n" + limitText(this._limit[worst]);
         this._field.text = live + limit + "\n" + history;
         this.colour(live.length,live.length + limit.length,LIMIT);
         this.colour(this._field.text.length - history.length,this._field.text.length,WORST);
         this.drawGraph();
         graphics.clear();
         graphics.beginFill(0x000000,0.5);
         graphics.drawRect(0,0,Math.max(this._field.width,this._graph.width) + 2 * PADDING,
            this._graph.y + SCALE_MS + PADDING);
         graphics.endFill();
         visible = true;
      }

      // The kept second with the worst frame, the newest of equal ones.
      protected function worstSlot() : int
      {
         var found:int = (this._next + SECONDS - 1) % SECONDS;
         for(var back:int = 1; back < this._count; back++)
         {
            var slot:int = (this._next + SECONDS - 1 - back) % SECONDS;
            if(this._worst[slot] > this._worst[found])
            {
               found = slot;
            }
         }
         return found;
      }

      protected function colour(from:int, to:int, value:uint) : void
      {
         var format:TextFormat = this._field.getTextFormat(from,to);
         format.color = value;
         this._field.setTextFormat(format,from,to);
      }

      // The bars, the newest at the right; the lines and their labels right of them.
      protected function drawGraph() : void
      {
         this._graph.x = PADDING;
         this._graph.y = this._field.y + this._field.height + 2;
         var g:Graphics = this._graph.graphics;
         g.clear();
         g.beginFill(0x000000,0.35);
         g.drawRect(0,0,SECONDS * BAR,SCALE_MS);
         g.endFill();
         for(var back:int = 0; back < this._count; back++)
         {
            var slot:int = (this._next + SECONDS - 1 - back) % SECONDS;
            var height:Number = Math.min(this._worst[slot],SCALE_MS);
            g.beginFill(COLOURS[this._limit[slot] - 1]);
            g.drawRect((SECONDS - 1 - back) * BAR,SCALE_MS - height,BAR - 1,height);
            g.endFill();
            if(this._worst[slot] > SCALE_MS)
            {
               // clamped: a white cap
               g.beginFill(TEXT);
               g.drawRect((SECONDS - 1 - back) * BAR,0,BAR - 1,2);
               g.endFill();
            }
         }
         for(var i:int = 0; i < LINES_MS.length; i++)
         {
            var y:Number = SCALE_MS - LINES_MS[i];
            g.beginFill(TEXT,0.45);
            g.drawRect(0,y,SECONDS * BAR,1);
            g.endFill();
            var label:TextField = this._labels[i];
            label.text = LocalizationData.format("st_srp_hud_perf_ms",(Math.round(LINES_MS[i] * 10) / 10).toString());
            label.x = SECONDS * BAR + 3;
            label.y = y - label.height / 2;
         }
      }

      protected static function limitText(code:uint) : String
      {
         return LocalizationData.getName(LIMITS[(code >= 1 && code <= LIMITS.length ? code : NONE) - 1]);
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
