package survarium.controls
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.DisplayObject;
   import flash.display.Loader;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.display.GradientType;
   import flash.external.ExternalInterface;
   import flash.filters.GlowFilter;
   import flash.geom.ColorTransform;
   import flash.geom.Matrix;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import flash.utils.getDefinitionByName;
   import survarium.Picture;
   import survarium.data.ItemData;
   import survarium.data.LocalizationData;
   import survarium.rooms.MapPictures;
   import survarium.rooms.RoomsText;

   // A mission's part of the results screen: the mission and its map under the plate, its objectives with
   // their states, the time and the restarts under the players' list (docs/notes/mission_report.md). The screen asks the game for
   // its match's report and the game answers before the call returns (`head`, then `task` for each);
   // without one the screen stays as it is.
   public class MissionResults extends Sprite
   {
      private static const LIGHT:uint = 0xE8EEF2;
      private static const GREY:uint = 0xA9B6BF;
      private static const DIM:uint = 0x84939E;
      private static const RED:uint = 0xF0705F;

      // The screen's places, in its units.
      private static const BANNER:Rectangle = new Rectangle(4,8,1189,218);
      private static const PICTURE_TOP:Number = 150;
      // The header's left part fades into dark, so that the mission's name is read on any map's picture: from the
      // left edge to nothing at this part of its width.
      private static const FADE:Number = 0.45;
      private static const COLUMN:Number = 322;
      private static const WIDTH:Number = 254;
      private static const HEADING:Number = 236;
      private static const FIRST_ROW:Number = 275;
      // The list ends by here: the column ends above the stashes' box.
      private static const LAST_ROW_END:Number = 552;
      // The time and the restarts: in the players' column, under the most players a mission has.
      private static const FACTS_LEFT:Number = 27;
      private static const FACTS_WIDTH:Number = 250;
      private static const FACTS_LINE:Number = 437;

      // The sizes of the column's rows, the screen's own first and then closer ones for a list too long for
      // them: the words' sizes (`name`, the word or count at the right, a reason) and the line spacing, the least
      // step from row to row and the room under a row's words (`crowded` ones for more than four rows), the
      // box's scale, the room kept before the right word, and how far a reason is drawn up to its task and
      // what follows it stands under it.
      private static const SIZES:Array = [
         {name:17,side:14,why:15,leading:-2,pitch:30,pad:11,crowdedPitch:27,crowdedPad:8,box:1,beside:14,whyUp:6,whyUnder:5},
         {name:15,side:12,why:14,leading:-2,pitch:22,pad:4,crowdedPitch:22,crowdedPad:4,box:1,beside:8,whyUp:4,whyUnder:3},
         {name:14,side:11,why:13,leading:-3,pitch:20.5,pad:2.5,crowdedPitch:20.5,crowdedPad:2.5,box:0.85,beside:4,whyUp:3,whyUnder:2}];

      // A task's state in a report.
      private static const OPEN:int = 0;
      private static const DONE:int = 1;
      private static const FAILED:int = 2;

      // Why a mission was lost or a task failed.
      private static const TIME_OUT:int = 1;
      private static const NOBODY_STANDING:int = 2;
      private static const DIED:int = 3;
      private static const WORDS:int = 4;

      // The stock screen's parts a mission has no use for.
      private static const UNUSED:Array = ["best_players_container","iconsTeam2","dropChanceLabel","dropChanceValueLabel",
         "percentSprite","treasureItem","droppedItem","searchIcon","spriteArrow","spriteTreasure","treasureCount","hintChanceArea",
         "treasureTextfield","noDroppedItemDescr","progressIndicator","txEnemy","txAlly","item_slot_renderer",
         "item_slot2_renderer","buyTreasureMaps"];

      // The values of srp_mission_report, and of each srp_mission_task after it, and what the found stashes
      // gave.
      private var _head:Array;
      private var _tasks:Array = [];
      private var _items:Array = [];
      // While the game is asked for the report, and gives it.
      private var _asking:Boolean = false;
      private var _hidden:Array = [];
      private var _backdrop:Sprite;
      private var _picture:Loader;
      private var _font:TextFormat;
      // Where the last list drawn ends: its next row's place.
      private var _end:Number;
      // The sizes the list is drawn in, one of SIZES.
      private var _sizes:Object;

      public function head(values:Array) : void
      {
         _head = values;
         _tasks = [];
         _items = [];
      }

      public function task(values:Array) : void
      {
         _tasks.push(values);
      }

      // What a found stash gave, which the game gives after the tasks as it gives a drop card's item (exe
      // patch 615). False when no stash of the report being given waits for it: the item is a card's then.
      public function stash(item:ItemData) : Boolean
      {
         if(!_asking || _head == null || _items.length >= int(_head[8]))
         {
            return false;
         }
         _items.push(item);
         return true;
      }

      // Asks for the match's report and draws what comes.
      public function open(screen:VictoryScreen, matchId:uint) : void
      {
         this.close();
         _asking = true;
         ExternalInterface.call("srp_mission_report",matchId);
         _asking = false;
         if(_head != null)
         {
            this.draw(screen);
         }
      }

      // The screen as it was, the report forgotten and the map's picture let go.
      public function close() : void
      {
         _head = null;
         _tasks = [];
         _items = [];
         for each(var part:DisplayObject in _hidden)
         {
            part.visible = true;
         }
         _hidden = [];
         if(_picture != null)
         {
            _picture.unloadAndStop();
            _picture = null;
         }
         if(_backdrop != null)
         {
            _backdrop.parent.removeChild(_backdrop);
            _backdrop = null;
         }
         if(parent != null)
         {
            parent.removeChild(this);
         }
         // (Scaleform's removeChildren throws on an empty container, and the screen closes this part before
         // every match's results: one at a time)
         while(this.numChildren > 0)
         {
            this.removeChildAt(0);
         }
      }

      private function draw(screen:VictoryScreen) : void
      {
         _font = screen.totalScore.columns.textFieldMoney.defaultTextFormat;
         this.hideStock(screen);
         var level:int = _head[1].indexOf("level_") == 0 ? int(_head[1].substr(6)) : 0;
         _backdrop = this.banner(level);
         // Over the stock header and its band, under the plate and all that stands over the screen.
         screen.addChildAt(_backdrop,screen.getChildIndex(screen.victoryPlate));
         screen.addChildAt(this,screen.getChildIndex(_backdrop) + 1);
         this.title(level);
         this.text(this,LocalizationData.getName("st_srp_results_objectives"),COLUMN,HEADING,WIDTH,15,GREY);
         addChild(this.fitted());
         this.facts();
         var stashes:int = int(_head[9]);
         // A lost match's player has no stashes, whatever the report says of the reason; and the box shows
         // only a report whose every found stash came with its item: else it stays empty.
         if(screen.won && stashes > 0 && stashes <= StashBox.MOST && _items.length == int(_head[8]))
         {
            addChild(new StashBox(_items,stashes,this.text,screen.hintItem));
         }
      }

      private function hideStock(screen:VictoryScreen) : void
      {
         for each(var name:String in UNUSED)
         {
            var part:DisplayObject = screen.hasOwnProperty(name) ? screen[name] as DisplayObject : null;
            this.hide(part);
         }
         // The stock header's band, where the map's picture stands.
         for(var i:int = 0; i < screen.numChildren; i++)
         {
            var band:DisplayObject = screen.getChildAt(i);
            var bounds:Rectangle = band.getBounds(screen);
            if(Math.abs(bounds.y - 148) < 2 && bounds.width > 1000)
            {
               this.hide(band);
            }
         }
         screen.victoryPlate.textScore.text = "";
      }

      private function hide(part:DisplayObject) : void
      {
         if(part != null && part.visible)
         {
            part.visible = false;
            _hidden.push(part);
         }
      }

      // The mission's map under the plate, shaded on its left for the words.
      private function banner(level:int) : Sprite
      {
         var box:Sprite = new Sprite();
         var row:Object = level > 0 ? MapPictures.map(level,0) : null;
         var picture:Class = row != null ? MapPictures.loading(int(row.loading)) : null;
         if(picture == null)
         {
            return box;
         }
         var mask:Shape = new Shape();
         mask.graphics.beginFill(0);
         mask.graphics.drawRect(BANNER.x,BANNER.y,BANNER.width,BANNER.height);
         var cut:Sprite = new Sprite();
         _picture = Picture.shown(picture);
         _picture.x = BANNER.x;
         _picture.y = BANNER.y - PICTURE_TOP;
         _picture.scaleX = _picture.scaleY = BANNER.width / Object(picture).WIDTH;
         cut.addChild(_picture);
         var fade:Shape = new Shape();
         var across:Matrix = new Matrix();
         across.createGradientBox(BANNER.width * FADE,BANNER.height,0,BANNER.x,BANNER.y);
         fade.graphics.beginGradientFill(GradientType.LINEAR,[0x0A1110,0x0A1110,0x0A1110],[0.85,0.65,0],[0,140,255],across);
         fade.graphics.drawRect(BANNER.x,BANNER.y,BANNER.width * FADE,BANNER.height);
         cut.addChild(fade);
         var shade:Bitmap = new Bitmap(new MissionShade(),"auto",true);
         shade.x = BANNER.x;
         shade.y = BANNER.y - BANNER.height * 0.33;
         shade.width = BANNER.width * 0.8;
         shade.height = BANNER.height * 1.35;
         cut.addChild(shade);
         box.addChild(cut);
         box.addChild(mask);
         cut.mask = mask;
         return box;
      }

      private function title(level:int) : void
      {
         this.text(this,LocalizationData.getName("st_srp_mode_mission").toUpperCase(),30,40,300,14,GREY);
         var title:TextField = this.text(this,_head[0],29,55,420,36,0xFFFFFF,"left",true);
         var under:Array = [];
         if(level > 0 && RoomsText.levelKey(level) != null && RoomsText.levelName(level) != _head[0])
         {
            under.push(RoomsText.levelName(level));
         }
         var difficulty:String = this.difficultyName(_head[2]);
         if(difficulty != "")
         {
            under.push(difficulty);
         }
         this.text(this,under.join("  \u00B7  "),30,109 + (title.numLines - 1) * title.textHeight / title.numLines,400,15,LIGHT);
      }

      private function difficultyName(value:String) : String
      {
         switch(value)
         {
            case "0":
               return LocalizationData.getName("st_srp_results_easy");
            case "1":
               return LocalizationData.getName("st_srp_results_normal");
            case "2":
               return LocalizationData.getName("st_srp_results_hard");
         }
         return "";
      }

      // A row a task, the mission's own first and the optional ones after them, each in the mission's order:
      // {text, side, state, optional, extra, failed, reason, lost, tasks}, `optional` whether a failure of it is
      // never red, `extra` whether it stands with the optional ones, `tasks` how many tasks the row stands for.
      private function taskRows() : Array
      {
         var rows:Array = [];
         var extras:Array = [];
         for each(var task:Array in _tasks)
         {
            var state:int = int(task[0]);
            var flags:int = int(task[1]);
            var counted:int = int(task[2]);
            var of:int = int(task[3]);
            var side:Array = [];
            var optional:Boolean = (flags & 1) != 0;
            var lost:Boolean = (flags & 2) != 0;
            if(optional)
            {
               side.push(LocalizationData.getName("st_srp_results_optional"));
            }
            if(of > 0)
            {
               side.push(counted + " / " + of);
            }
            var reason:String = state == FAILED || lost ? this.reason(int(task[5]),task[6]) : "";
            if(lost && reason == "")
            {
               reason = this.reason(int(_head[3]),_head[4]);
            }
            (optional ? extras : rows).push({text:task[4],side:side.join("  "),done:state == DONE && !lost,
               failed:state == FAILED || lost,begun:state == OPEN && counted > 0,optional:optional && !lost,
               extra:optional,reason:reason,lost:lost,tasks:1});
         }
         return rows.concat(extras);
      }

      private function stashRow() : Object
      {
         var found:int = int(_head[8]);
         var total:int = int(_head[9]);
         if(total <= 0)
         {
            return null;
         }
         return {text:LocalizationData.getName("st_srp_results_stashes"),side:found + " / " + total,done:found >= total,
            failed:false,begun:found > 0,optional:false,extra:false,reason:"",lost:false,tasks:0};
      }

      private function reason(why:int, words:String) : String
      {
         switch(why)
         {
            case TIME_OUT:
               return LocalizationData.getName("st_srp_results_time_out");
            case NOBODY_STANDING:
               return LocalizationData.getName("st_srp_results_nobody_standing");
            case DIED:
               return LocalizationData.format("st_srp_results_is_dead",words);
            case WORDS:
               // as the panel's lines have it, without the full stop
               var stop:Boolean = words.charAt(words.length - 1) == "." && words.charAt(words.length - 2) != ".";
               return stop ? words.substr(0,words.length - 1) : words;
         }
         return "";
      }

      // The list that fits. Every row, in the screen's own sizes, else in closer ones; then, in the closest,
      // without the reasons of lost optional tasks; then the mission's done tasks in one row, the two latest still
      // named; then all of them in that row; then as many rows as fit and "and N more", the task that lost the
      // mission always among them and the optional ones kept before the mission's own.
      private function fitted() : Sprite
      {
         var rows:Array = this.taskRows();
         var stashes:Object = this.stashRow();
         var list:Sprite = null;
         for each(var sizes:Object in SIZES)
         {
            _sizes = sizes;
            list = this.list(rows,stashes,null);
            if(list != null)
            {
               return list;
            }
         }
         for each(var row:Object in rows)
         {
            if(row.optional)
            {
               row.reason = "";
            }
         }
         var done:int = 0;
         for each(row in rows)
         {
            done += this.folds(row) ? 1 : 0;
         }
         list = this.list(rows,stashes,null);
         if(list == null && done >= 4)
         {
            list = this.list(this.fold(rows,done - 2,true),stashes,null);
         }
         if(list != null)
         {
            return list;
         }
         if(done >= 2)
         {
            rows = this.fold(rows,done,false);
            list = this.list(rows,stashes,null);
            if(list != null)
            {
               return list;
            }
         }
         return this.shortened(rows,stashes);
      }

      // As many rows as fit, and "and N more".
      private function shortened(rows:Array, stashes:Object) : Sprite
      {
         var shown:Array = [];
         for each(var row:Object in rows)
         {
            shown.push(row.lost);
         }
         var order:Array = [];
         for each(var extra:Boolean in [true,false])
         {
            for(var i:int = 0; i < rows.length; i++)
            {
               if(!shown[i] && rows[i].extra == extra)
               {
                  order.push(i);
               }
            }
         }
         for each(var next:int in order)
         {
            shown[next] = true;
            if(this.list(this.chosen(rows,shown),stashes,this.more(rows,shown)) == null)
            {
               shown[next] = false;
               break;
            }
         }
         var list:Sprite = this.list(this.chosen(rows,shown),stashes,this.more(rows,shown));
         // Even the lost task alone too long for the column: it is drawn all the same.
         return list != null ? list : this.drawn(this.chosen(rows,shown),this.more(rows,shown));
      }

      // Whether a row may be told together with others: one of the mission's own tasks, done.
      private function folds(row:Object) : Boolean
      {
         return row.done && !row.extra;
      }

      // The `count` oldest of the rows that fold as one, where the first of them stood; `others` whether some
      // done ones are still named beside it.
      private function fold(rows:Array, count:int, others:Boolean) : Array
      {
         var out:Array = [];
         var taken:int = 0;
         var told:String = others ? "st_srp_hud_tasks_more_done" : "st_srp_results_tasks_done";
         for each(var row:Object in rows)
         {
            if(this.folds(row) && taken < count)
            {
               if(taken == 0)
               {
                  out.push({text:LocalizationData.format(told,count),side:"",done:true,failed:false,
                     begun:false,optional:false,extra:false,reason:"",lost:false,tasks:count});
               }
               taken++;
               continue;
            }
            out.push(row);
         }
         return out;
      }

      private function chosen(rows:Array, shown:Array) : Array
      {
         return rows.filter(function(row:Object, i:int, all:Array) : Boolean
         {
            return shown[i];
         });
      }

      private function more(rows:Array, shown:Array) : String
      {
         var left:int = 0;
         for(var i:int = 0; i < rows.length; i++)
         {
            left += shown[i] ? 0 : rows[i].tasks;
         }
         return left > 0 ? LocalizationData.format("st_srp_results_and_more",left) : null;
      }

      // The rows drawn, then the stashes and "and N more"; null when they are too long.
      private function list(rows:Array, stashes:Object, more:String) : Sprite
      {
         var box:Sprite = this.drawn(stashes != null ? rows.concat([stashes]) : rows,more);
         return _end <= LAST_ROW_END ? box : null;
      }

      // The rows, a thin line before the optional ones, "and N more" where some are left out, and why the
      // mission was lost where no task is the one that lost it; `_end` where the next row would start.
      private function drawn(rows:Array, more:String) : Sprite
      {
         var box:Sprite = new Sprite();
         var y:Number = FIRST_ROW;
         var tight:Boolean = rows.length > 4;
         var pitch:Number = tight ? _sizes.crowdedPitch : _sizes.pitch;
         var pad:Number = tight ? _sizes.crowdedPad : _sizes.pad;
         var own:Boolean = false;
         for each(var row:Object in rows)
         {
            if(row.extra && own)
            {
               this.line(box,COLUMN,y - 2,WIDTH);
               y += 4;
            }
            own = !row.extra && row.tasks > 0;
            var red:Boolean = row.failed && !row.optional;
            var pale:Boolean = !row.done && !row.begun && !red;
            var room:Number = WIDTH - 30;
            if(row.side != "")
            {
               var side:TextField = this.text(box,row.side,COLUMN,y + 2,WIDTH,_sizes.side,pale ? DIM : GREY,"right");
               room -= side.textWidth + _sizes.beside;
            }
            var colour:uint = red ? RED : pale ? DIM : LIGHT;
            var name:TextField = this.text(box,row.text,COLUMN + 30,y,room,_sizes.name,colour,"left",true,_sizes.leading);
            var label:Number = 0;
            // A word of the title would be cut beside the label: the title takes the column and the label
            // stands under it.
            if(row.side != "" && this.cutsAWord(name,row.text))
            {
               box.removeChild(name);
               name = this.text(box,row.text,COLUMN + 30,y,WIDTH - 30,_sizes.name,colour,"left",true,_sizes.leading);
               side.y = y + name.textHeight + 2;
               label = side.textHeight + 2;
            }
            this.mark(box,y + 3,row);
            y += Math.max(pitch,name.textHeight + label + pad);
            if(row.reason != "")
            {
               var why:TextField = this.text(box,row.reason,COLUMN + 30,y - _sizes.whyUp,WIDTH - 30,_sizes.why,
                  red ? RED : DIM,"left",true,0);
               y += why.textHeight + _sizes.whyUnder;
            }
         }
         if(more != null)
         {
            var left:TextField = this.text(box,more,COLUMN + 30,y,WIDTH - 30,_sizes.name,GREY,"left",true);
            y += left.textHeight + pad;
         }
         var below:String = this.under();
         if(below != "")
         {
            // the whole mission's, so at the list's left edge and a row apart from the tasks
            var lost:TextField = this.text(box,below,COLUMN,y + 18,WIDTH,15,RED,"left",true,0);
            y += 18 + lost.textHeight + 5;
         }
         _end = y;
         return box;
      }

      // Whether a word of `value` is wider than the field, which would break it in two.
      private function cutsAWord(field:TextField, value:String) : Boolean
      {
         var probe:TextField = new TextField();
         probe.embedFonts = true;
         probe.defaultTextFormat = field.defaultTextFormat;
         for each(var word:String in value.split(" "))
         {
            probe.text = word;
            if(probe.textWidth > field.width - 4)
            {
               return true;
            }
         }
         return false;
      }

      // Why the mission was lost, where no task is the one that lost it.
      private function under() : String
      {
         for each(var task:Array in _tasks)
         {
            if((int(task[1]) & 2) != 0)
            {
               return "";
            }
         }
         return this.reason(int(_head[3]),_head[4]);
      }

      // The game's own box: ticked for done, its cross over it for failed (grey for an optional one).
      private function mark(box:Sprite, y:Number, row:Object) : void
      {
         var Box:Class = getDefinitionByName(row.done ? "check_checked" : "check_unchecked") as Class;
         var square:Bitmap = new Bitmap(new Box() as BitmapData,"auto",true);
         square.scaleX = square.scaleY = _sizes.box;
         square.x = COLUMN;
         // the box's middle stays where the screen's own box has it
         var middle:Number = y - 2 + square.height / _sizes.box / 2;
         square.y = middle - square.height / 2;
         box.addChildAt(square,0);
         if(row.failed)
         {
            var Cross:Class = getDefinitionByName("panel_clan_fla.ClanInviteCross_49") as Class;
            var cross:DisplayObject = new Cross() as DisplayObject;
            var bounds:Rectangle = cross.getBounds(cross);
            cross.scaleX = cross.scaleY = _sizes.box;
            cross.x = COLUMN + square.width / 2 - (bounds.x + bounds.width / 2) * _sizes.box;
            cross.y = middle - (bounds.y + bounds.height / 2) * _sizes.box;
            if(row.optional)
            {
               cross.transform.colorTransform = new ColorTransform(0,0,0,1,0x84,0x93,0x9E,0);
            }
            box.addChildAt(cross,1);
         }
      }

      // The window's thin line.
      private function line(box:Sprite, x:Number, y:Number, w:Number) : void
      {
         var drawn:Shape = new Shape();
         drawn.graphics.beginFill(0x7E8E98,0.35);
         drawn.graphics.drawRect(x,y,w,1);
         box.addChild(drawn);
      }

      private function facts() : void
      {
         if(_head[5] == "")
         {
            return;
         }
         this.line(this,FACTS_LEFT,FACTS_LINE,FACTS_WIDTH);
         var y:Number = FACTS_LINE + 12;
         var seconds:int = int(_head[5]);
         var clock:String = (seconds >= 3600 ? int(seconds / 3600) + ":" + this.two(int(seconds / 60) % 60) : String(int(seconds / 60)))
            + ":" + this.two(seconds % 60);
         var rows:Array = [[LocalizationData.getName("st_srp_hud_brief_time"),clock]];
         if(int(_head[7]) > 0)
         {
            rows.push([LocalizationData.getName("st_srp_results_restarts_used"),_head[6] + " / " + _head[7]]);
         }
         for each(var row:Array in rows)
         {
            this.text(this,row[0],FACTS_LEFT,y + 2,190,15,GREY);
            this.text(this,row[1],FACTS_LEFT + FACTS_WIDTH - 100,y,100,17,LIGHT,"right");
            y += 28;
         }
      }

      private function two(value:int) : String
      {
         return value < 10 ? "0" + value : String(value);
      }

      private function text(box:Sprite, value:String, x:Number, y:Number, w:Number, size:Number, colour:uint,
         align:String = "left", wrap:Boolean = false, leading:Number = -2) : TextField
      {
         var field:TextField = new TextField();
         var format:TextFormat = new TextFormat(_font.font,size,colour,_font.bold);
         format.align = align;
         format.leading = leading;
         field.defaultTextFormat = format;
         field.embedFonts = true;
         field.selectable = false;
         field.mouseEnabled = false;
         field.multiline = field.wordWrap = wrap;
         field.x = x;
         field.y = y;
         field.width = w;
         field.text = value;
         field.height = wrap ? field.textHeight + 8 : size + 8;
         field.filters = [new GlowFilter(0x0A1210,0.55,3,3,1.4,2)];
         box.addChild(field);
         return field;
      }
   }
}
