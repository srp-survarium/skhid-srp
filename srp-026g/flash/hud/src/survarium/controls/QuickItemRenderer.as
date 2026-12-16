package survarium.controls
{
   import flash.display.MovieClip;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.filters.GlowFilter;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import flash.text.TextFormatAlign;
   import flash.geom.Rectangle;
   import flash.geom.ColorTransform;
   import flash.utils.Timer;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.DragSlot;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.data.ListData;
   import scaleform.clik.interfaces.IListItemRenderer;
   import survarium.Util;
   import survarium.constants.Colors;
   import survarium.core.Icon;
   
   import survarium.data.LocalizationData;

   public class QuickItemRenderer extends DragSlot implements IListItemRenderer
   {
      
      protected var _index:uint = 0;
      
      protected var _icon:uint;
      
      protected var _timer:Timer = new Timer(1000);
      
      protected var _timer_text:Timer = new Timer(1000);
      
      protected var _owner:UIComponent;
      
      protected var _selectable:Boolean = true;
      
      protected var _selected:Boolean = false;
      
      protected var _highlighted:Boolean = false;
      
      protected var _run_st:int = 0;
      
      protected var _run_end:int = 0;
      
      public var keyBind:TextField;
      
      public var count:TextField;
      
      public var cooldDownTx:TextField;
      
      public var overCooldown:MovieClip;
      
      public var count_timer:TextField;
      
      public var artifact_background:Sprite;
      
      public var timerBack:MovieClip;
      
      public var background:MovieClip;
      
      public var glow:MovieClip;
      
      protected var _lastCount:int = -1;
      
      protected var _lastTimer:int = -1;
      
      protected var _lastId:int = -1;
      
      protected var _bitmapColored:Boolean = true;
      
      // The countdown's own colour and filters (the movie's: white, a black shadow), and a tank's
      // while its Oxygen Rush runs: Colors.SPEED_BOOST over the same shadow, in a glow of the hud's
      // blue (Colors.SPEED_BOOST_GLOW).
      private var _timerColor:uint;

      private var _timerFilters:Array;

      private var _boostedFilters:Array;

      private var _recovery:Shape;
      
      public function QuickItemRenderer()
      {
         super();
         _stateMap = {
            def:["default"],
            disabled:["disabled"],
            cooldown:["cooldown"]
         };
         this._timer.repeatCount = 10;
         this._timer.start();
         this.artifact_background.visible = false;
         this.glow.gotoAndStop(1);
         if(contentCanvas)
         {
            (contentCanvas as MovieClip).gotoAndStop(1);
         }
      }
      
      override public function set content(value:Sprite) : void
      {
         var container:MovieClip;
         trace("QIR::setContetn:",name,contentCanvas,value);
         if(value != _content)
         {
            container = (contentCanvas as MovieClip).container;
            if(_content)
            {
               _content.transform.colorTransform = new ColorTransform();
               if(container.contains(_content))
               {
                  container.removeChild(_content);
               }
            }
            _content = value;
            if(_content == null)
            {
               return;
            }
            if(_content != this)
            {
               _content.x = 0;
               _content.y = 0;
               container.addChild(_content);
               _content.mouseChildren = false;
            }
         }
      }
      
      public function get owner() : UIComponent
      {
         return this._owner;
      }
      
      public function set owner(value:UIComponent) : void
      {
         _owner = value;
      }
      
      public function get selectable() : Boolean
      {
         return this._selectable;
      }
      
      public function set selectable(value:Boolean) : void
      {
         _selectable = value;
      }
      
      public function get highlighted() : Boolean
      {
         return this._highlighted;
      }
      
      public function set highlighted(value:Boolean) : void
      {
         _highlighted = value;
         this.setState("out");
      }
      
      public function get selected() : Boolean
      {
         return this._selected;
      }
      
      public function set selected(value:Boolean) : void
      {
         _selected = value;
      }
      
      public function set disabled(value:Boolean) : void
      {
         enabled = !value;
         if(value == true)
         {
            this.setState("disabled");
         }
         else
         {
            this.setState("out");
         }
      }
      
      public function get disabled() : Boolean
      {
         return !enabled;
      }
      
      override public function set enabled(value:Boolean) : void
      {
         if(!value)
         {
            this.setState("disabled");
         }
         super.enabled = value;
      }
      
      override public function get data() : Object
      {
         return _data;
      }
      
      override public function set data(value:Object) : void
      {
         if(_data == value)
         {
            return;
         }
         _data = value;
         if(_data && _data.cooldown != undefined && _data.cooldown > 0)
         {
            this.setState("cooldown");
         }
         else
         {
            this.setState("def");
         }
         invalidateData();
      }
      
      public function get index() : uint
      {
         return this._index;
      }
      
      public function set index(value:uint) : void
      {
         _index = value;
         _descriptor = value;
      }
      
      public function setListData(listData:ListData) : void
      {
         index = listData.index;
         selected = listData.selected;
      }
      
      public function setData(data:Object) : void
      {
         this.data = data;
      }
      
      override public function toString() : String
      {
         return "[QuickItemRenderer " + name + "]";
      }
      
      protected function updateSlot() : void
      {
         var _scale:Number;
         var sec:int;
         var contentContainer:MovieClip;
         var grayIcon:Icon;
         this.showRecovery(_data && _data.is_artefact ? _data.recovery : null);
         if(_data != null)
         {
            trace("QIR::",_data.is_artefact);
            enabled = _data.enabled;
            this.artifact_background.visible = _data.is_artefact == true;
            if(_data.enabled)
            {
               trace("sc_01");
               content = _data.icon;
               _scale = Math.min(110 / _content.width,110 / _content.height);
               contentCanvas.scaleX = _scale / scaleX;
               contentCanvas.scaleY = contentCanvas.scaleX;
               contentCanvas.y = 9;
               contentCanvas.x = -11;
            }
            else
            {
               content = null;
            }
            if(this.keyBind)
            {
               this.showKey(_data.enabled && _data.hotkey ? _data.hotkey : "");
            }
            if(this.count)
            {
               if(this._lastCount != _data.count)
               {
                  if(this._lastCount != -1 && this._lastCount != _data.count && this._lastId == _data.icon_id)
                  {
                     trace("contentContainer::playAsItemGlow");
                     if(contentCanvas)
                     {
                        (contentCanvas as MovieClip).gotoAndPlay("glow");
                     }
                  }
                  _lastCount = _data.count;
                  _lastId = _data.icon_id;
               }
               if(_data.wearPower != undefined && _data.is_artefact)
               {
                  // "100% -> 80%": plain ASCII, as the lobby's MatchEffects.ARROW (the cell's Open Sans
                  // Condensed Bold has no arrow, U+2192, nor does any copy in the game: it drew nothing),
                  // on one line (oneLine: the field wrapped it at its blanks and showed "100%" alone)
                  this.showCount(_data.previousPower ? _data.previousPower + " -> " + _data.wearPower : _data.wearPower);
               }
               else if(_data.count > 1 && _data.enabled)
               {
                  this.showCount("x" + _data.count);
               }
               else
               {
                  this.showCount("");
               }
            }
            if(_data.timer != undefined || _data.activitySeconds > 0)
            {
               sec = _data.activitySeconds > 0 ? int(_data.activitySeconds) : int(_data.timer);
               contentContainer = contentCanvas as MovieClip;
               trace("_lastTimer::",this._lastId,_data.icon_id,this._lastTimer,sec,"cooldown::",_data.cooldown);
               if(sec != 0)
               {
                  this.count_timer.text = Util.getZeroString(sec);
                  var boosted:Boolean = _data.activityPhase == QuickSlots.ACTIVITY_BOOSTED;
                  this.count_timer.textColor = boosted ? Colors.SPEED_BOOST : this._timerColor;
                  this.count_timer.filters = boosted ? this._boostedFilters : this._timerFilters;
                  this.timerBack.visible = true;
                  trace("contentContainer::check_glow",contentContainer,contentContainer.currentFrame,this._lastTimer,sec,this._lastId,_data.icon_id);
                  if(_data.is_artefact && contentContainer && (contentContainer.currentFrame < 11 || contentContainer.currentFrame == 20))
                  {
                     if(this._lastTimer != sec)
                     {
                        if(this._lastTimer != -1 && this._lastTimer != sec && this._lastId == _data.icon_id)
                        {
                           trace("contentContainer::playAsArtifact");
                           if(contentContainer)
                           {
                              contentContainer.gotoAndPlay("glow_container");
                           }
                        }
                        _lastTimer = sec;
                        _lastId = _data.icon_id;
                     }
                  }
               }
               else
               {
                  trace("grayIcon::",_data.grayIcon,_data.is_artefact);
                  if(_data.grayIcon)
                  {
                     grayIcon = _data.grayIcon;
                     trace("sc_02");
                     content = grayIcon;
                  }
                  this.count_timer.text = "";
                  this.timerBack.visible = false;
                  if(contentContainer && contentContainer.currentFrame > 10)
                  {
                     contentContainer.gotoAndStop(1);
                  }
               }
            }
            else
            {
               contentContainer = contentCanvas as MovieClip;
               if(contentContainer && contentContainer.currentFrame > 10)
               {
                  contentContainer.gotoAndStop(1);
               }
               this.count_timer.text = "";
               this.timerBack.visible = false;
            }
            if(_data.cooldown != undefined && _data.cooldown > 0)
            {
               if(this.overCooldown)
               {
                  this.overCooldown.alpha = 0.3;
                  this.overCooldown.gotoAndStop(1);
                  this.overCooldown.rotation = -90;
                  this.drawSegment(this.overCooldown,6,-11,34,1,_data.cooldown / 100 * 360);
               }
               if(_data.grayIcon)
               {
                  grayIcon = _data.grayIcon;
                  trace("sc_04");
                  content = grayIcon;
               }
            }
            else
            {
               if(this.overCooldown) this.overCooldown.graphics.clear();
               trace("!cooldnown::",_data.timer,_data.is_artefact,_data.icon_id,_data.grayIcon);
               if(_data.icon_id != 13 && _data.icon_id != 42 && _data.icon_id != 67 && _data.icon_id != 74 && _data.icon_id != 110 && _data.icon_id != 113)
               {
                  this.setState("def");
                  if(_data.grayIcon)
                  {
                     trace("sc_03");
                     content = _data.icon;
                  }
               }
            }
         }
         else
         {
            content = null;
            if(this.overCooldown) this.overCooldown.graphics.clear();
            _lastCount = -1;
            _lastTimer = -1;
            _lastId = -1;
            if(this.keyBind)
            {
               this.keyBind.text = "";
            }
            if(this.count)
            {
               this.showCount("");
            }
            if(this.count_timer)
            {
               this.count_timer.text = "";
            }
            if(this.timerBack)
            {
               this.timerBack.visible = false;
            }
         }
         if(_content)
         {
            // Medical icons are mostly white already. Desaturation alone is
            // invisible; dim the icon itself while the native delay is pending,
            // and tint it red while a drug a bullet stopped is shown (patch 84).
            // This dynamic child is not controlled by the renderer's timeline.
            var phase:uint = _data ? uint(_data.activityPhase) : 0;
            if(phase == QuickSlots.ACTIVITY_INTERRUPTED)
            {
               _content.transform.colorTransform = new ColorTransform(1,0.3,0.3);
            }
            else
            {
               var shade:Number = phase == 1 ? 0.5 : 1;
               _content.transform.colorTransform = new ColorTransform(shade,shade,shade);
            }
         }
      }
      
      private function drawSegment(target:Sprite, x:Number, y:Number, r:Number, aStart:Number, aEnd:Number, step:Number = 10) : void
      {
         var degreesPerRadian:Number = Math.PI / 180;
         aStart *= degreesPerRadian;
         aEnd *= degreesPerRadian;
         step *= degreesPerRadian;
         target.graphics.clear();
         target.graphics.moveTo(x,y);
         target.graphics.beginFill(16777215,1);
         for(var theta:Number = aStart; theta < aEnd; theta += Math.min(step,aEnd - theta))
         {
            target.graphics.lineTo(x + r * Math.cos(theta),y + r * Math.sin(theta));
         }
         target.graphics.lineTo(x + r * Math.cos(aEnd),y + r * Math.sin(aEnd));
         target.graphics.lineTo(x,y);
      }
      
      // The cell's key and its count, each on one line. A text that fits sits in its field as the
      // movie has it. A longer one (exe patch 258's "Hold G" for a quick key that is a key's hold
      // alone; a long key name; a combat artefact's change of power, "100% -> 80%") would be wrapped
      // at its blanks and cut to its first word ("Hold", "100%"): the field is made as wide as the
      // text, from its text's anchor (leftwards for a right-aligned field, as the count is), kept
      // inside the cell's own column, and the text a point smaller at a time (to MIN_KEY_SIZE) while
      // it is wider than the column, so no neighbour is drawn over.
      private static const MIN_KEY_SIZE:Number = 8;

      // Each field's own place and size, as the movie has them ({x, width, size}; read at its first text).
      private var _keyBox:Object = null;
      private var _countBox:Object = null;

      private function showKey(text:String) : void
      {
         _keyBox = oneLine(this.keyBind,_keyBox,text);
      }

      // The percentage is usable power. The thin line fills toward the next
      // restored use. A renderer can be reused for a different slot or item.
      private function showRecovery(percent:Object) : void
      {
         if(percent == null)
         {
            if(_recovery) _recovery.visible = false;
            return;
         }
         if(!_recovery)
         {
            _recovery = new Shape();
            _recovery.name = "artefactRecovery";
            addChild(_recovery);
         }
         var cell:Rectangle = this.background != null ? this.background.getBounds(this) : this.artifact_background.getBounds(this);
         var barWidth:Number = Math.max(1,Math.floor(cell.width) - 8);
         _recovery.x = Math.round(cell.left) + 4;
         _recovery.y = Math.round(cell.bottom) - 4;
         _recovery.graphics.clear();
         _recovery.graphics.beginFill(0x07121A,0.85);
         _recovery.graphics.drawRect(0,0,barWidth,3);
         _recovery.graphics.endFill();
         _recovery.graphics.beginFill(Colors.SPEED_BOOST);
         _recovery.graphics.drawRect(0,0,Math.floor(barWidth * Number(percent) / 100),2);
         _recovery.graphics.endFill();
         _recovery.visible = true;
      }

      private function showCount(text:String) : void
      {
         _countBox = oneLine(this.count,_countBox,text);
      }

      // `text` in `field` on one line (above); `box` the field's own place and size, null the first
      // time: returned, to be handed back.
      private function oneLine(field:TextField, box:Object, text:String) : Object
      {
         if(box == null)
         {
            box = {x:field.x, width:field.width, size:Number(field.defaultTextFormat.size)};
         }
         var format:TextFormat = field.defaultTextFormat;
         format.size = box.size;
         field.autoSize = TextFieldAutoSize.NONE;
         field.multiline = false;
         field.wordWrap = false;
         field.x = box.x;
         field.width = box.width;
         field.text = text;
         field.setTextFormat(format);
         if(text == "" || field.textWidth + 4 <= box.width)
         {
            return box;
         }
         var cell:Rectangle = this.background != null ? this.background.getBounds(this) : new Rectangle(box.x,0,box.width,0);
         var column:Number = this._owner != null && Object(this._owner).columnWidth > 0 ? Object(this._owner).columnWidth : cell.width;
         var left:Number = Math.min(cell.left,box.x);
         var room:Number = Math.max(box.width,column - 2);
         for(var size:Number = box.size; field.textWidth + 4 > room && size > MIN_KEY_SIZE; )
         {
            size--;
            format.size = size;
            field.setTextFormat(format);
         }
         var need:Number = Math.min(room,Math.ceil(field.textWidth) + 4);
         var x:Number = format.align == TextFormatAlign.RIGHT ? box.x + box.width - need
            : format.align == TextFormatAlign.CENTER ? box.x + (box.width - need) / 2 : box.x;
         field.x = Math.max(left,Math.min(x,left + room - need));
         field.width = need;
         return box;
      }

      override protected function configUI() : void
      {
         super.configUI();
         this.count.defaultTextFormat = this.count.getTextFormat();
         this.keyBind.defaultTextFormat = this.keyBind.getTextFormat();
         this.count_timer.defaultTextFormat = this.count_timer.getTextFormat();
         this._timerColor = uint(this.count_timer.defaultTextFormat.color);
         this._timerFilters = this.count_timer.filters;
         this._boostedFilters = this._timerFilters.concat([new GlowFilter(Colors.SPEED_BOOST_GLOW,0.6,6,6,1.5,2)]);
      }
      
      override protected function setState(state:String) : void
      {
         if(!enabled)
         {
            return;
         }
         super.setState(state);
      }
      
      override protected function draw() : void
      {
         super.draw();
         if(isInvalid(InvalidationType.DATA))
         {
            this.updateSlot();
         }
      }
   }
}

