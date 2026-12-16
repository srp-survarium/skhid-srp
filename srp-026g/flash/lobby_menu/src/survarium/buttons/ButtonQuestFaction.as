package survarium.buttons
{
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import temp_test_fla.weapon_compare_mc_8;
   import flash.events.MouseEvent;
   import flash.events.TimerEvent;
   import scaleform.clik.controls.StatusIndicator;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.utils.Constraints;
   import scaleform.gfx.MouseEventEx;
   import survarium.Util;
   
   public class ButtonQuestFaction extends ButtonIconCenter
   {
      
      public var progressIndicator:StatusIndicator;
      
      public var selectedIcon:Sprite;
      
      private var prestige:TextField;
      private var _active:Boolean = false;
      
      protected var statesActive:Vector.<String> = Vector.<String>(["active_",""]);
      
      public function ButtonQuestFaction()
      {
         super();
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         if(!constraintsDisabled && constraints)
         {
            constraints.addElement("selectedIcon",this.selectedIcon,Constraints.RIGHT);
            constraints.addElement("progressIndicator",this.progressIndicator,Constraints.LEFT | Constraints.RIGHT);
         }
      }
      
      override public function set data(value:Object) : void
      {
         if(value && value.faction_enabled != undefined)
         {
            enabled = value.faction_enabled;
         }
         _active = value && value.selected;
         super.data = value;
         invalidateData();
         setState(state);
         invalidateState();
      }
      
      override protected function handleMouseRelease(event:MouseEvent) : void
      {
         _autoRepeatEvent = null;
         var eventEx:MouseEventEx = event as MouseEventEx;
         var mouseIndex:uint = eventEx == null ? 0 : eventEx.mouseIdx;
         var buttonIndex:uint = eventEx == null ? MouseEventEx.LEFT_BUTTON : eventEx.buttonIdx;
         var clickEvent:ButtonEvent;
         if(buttonIndex != MouseEventEx.LEFT_BUTTON)
         {
            return;
         }
         _mouseDown ^= 1 << mouseIndex;
         if(_mouseDown == 0 && _repeatTimer)
         {
            _repeatTimer.stop();
            _repeatTimer.reset();
            _repeatTimer.removeEventListener(TimerEvent.TIMER_COMPLETE,beginRepeat);
            _repeatTimer.removeEventListener(TimerEvent.TIMER,handleRepeat);
            _repeatTimer = null;
         }
         setState("release");
         handleClick(mouseIndex);
         if(!_isRepeating)
         {
            clickEvent = new ButtonEvent(ButtonEvent.CLICK,true,false,mouseIndex,buttonIndex,false,false);
            dispatchEvent(clickEvent);
         }
         _isRepeating = false;
      }
      
      override protected function updateAfterStateChange() : void
      {
         if(!initialized)
         {
            return;
         }
         if(constraints != null && !constraintsDisabled)
         {
            constraints.updateElement("progressIndicator",this.progressIndicator);
            constraints.updateElement("selectedIcon",this.selectedIcon);
         }
         super.updateAfterStateChange();
      }
      
      override protected function getStatePrefixes() : Vector.<String>
      {
         return super.getStatePrefixes();
      }
      
      override protected function updateText() : void
      {
         trace("BQF::",icon,_data,this.progressIndicator);
         this.selectedIcon.visible = this._active;
         if(_data && _data.faction_prestige)
         {
            if(!prestige)
            {
               var sample:weapon_compare_mc_8 = new weapon_compare_mc_8();
               sample.indicator.validateNow();
               prestige = sample.indicator.textFieldLabel;
               prestige.styleSheet = null;
               var fmt:TextFormat = prestige.defaultTextFormat;
               fmt.align = "center";
               fmt.size = 17;
               fmt.color = 0xe9ba74;
               prestige.defaultTextFormat = fmt;
               prestige.multiline = prestige.wordWrap = prestige.mouseEnabled = false;
               prestige.x = 3;
               prestige.y = 9;
               prestige.height = 25;
               addChild(prestige);
            }
            prestige.text = _data.faction_prestige;
            prestige.width = Math.max(60,prestige.textWidth + 4);
            prestige.scaleX = 60 / prestige.width;
            prestige.visible = true;
         }
         else if(prestige) prestige.visible = false;
         if(_data)
         {
            _data.icon = _data.faction_id;
            _data.name = Util.styledChar(_data.faction_name,"white") + "\n" + _data.faction_label + Util.styledChar("fff\n\n\n","small") + _data.faction_hint;
            if(this.progressIndicator)
            {
               this.progressIndicator.maximum = 100;
               this.progressIndicator.value = _data.faction_progress;
               this.progressIndicator.validateNow();
            }
         }
         super.updateText();
         if(icon && _data)
         {
            if(selected || this._active || state == "over")
            {
               icon.alpha = enabled ? 1 : 0.6;
               this.progressIndicator.alpha = icon.alpha;
               this.selectedIcon.alpha = selected ? 1 : 0.8;
            }
            else
            {
               icon.alpha = enabled == true ? 0.8 : 0.3;
               this.progressIndicator.alpha = icon.alpha;
               this.selectedIcon.alpha = icon.alpha;
            }
         }
      }
   }
}

