package survarium.buttons
{
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.utils.clearInterval;
   import flash.utils.setInterval;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.events.ComponentEvent;
   
   public class BottomTab extends ButtonBlink
   {
      
      public var icon:Sprite;
      
      public var new_icon:Sprite;
      
      public var background:Sprite;
      
      protected var flashInterval:int;
      
      protected var _actualWidth:int = 82;
      
      protected var _maxSize:uint = 146;
      
      public function BottomTab()
      {
         super();
         addEventListener(Event.RENDER,this.step);
      }
      
      override public function set width(param1:Number) : void
      {
         if(this.background)
         {
            this.background.width = param1;
            this.new_icon.width = param1 - 7;
         }
         else
         {
            super.width = param1;
         }
      }
      
      override public function get width() : Number
      {
         if(this.background)
         {
            return this.background.width;
         }
         return super.width;
      }
      
      override public function set data(param1:Object) : void
      {
         _data = param1;
         invalidate(InvalidationType.DATA);
      }
      
      protected function fnc_flash() : void
      {
      }
      
      override protected function configUI() : void
      {
         textField.mouseEnabled = false;
         super.configUI();
      }
      
      override protected function updateText() : void
      {
         preventAutosizing = true;
         mouseChildren = true;
         textField.mouseEnabled = false;
         this.icon.mouseEnabled = false;
         this.background.mouseEnabled = false;
         if(_data)
         {
            textField.text = _data.name;
         }
         this.width = this._actualWidth;
         if(Boolean(_data) && (Boolean(selected || !_data.blink)) && this.flashInterval != 0)
         {
            clearInterval(this.flashInterval);
            this.flashInterval = 0;
            _data.blink = false;
            if(this.new_icon)
            {
               this.new_icon.alpha = 0;
            }
            textField.text = _data.name;
         }
      }
      
      override protected function draw() : void
      {
         if(_data)
         {
            if(Boolean(_data.blink) && !this.flashInterval)
            {
               invalidate(InvalidationType.STATE);
               this.flashInterval = setInterval(this.fnc_flash,200);
               blink = true;
            }
         }
         if(isInvalid(InvalidationType.STATE))
         {
            if(_newFrame)
            {
               gotoAndPlay(_newFrame);
               _newFrame = null;
            }
            if(_newFocusIndicatorFrame)
            {
               focusIndicator.gotoAndPlay(_newFocusIndicatorFrame);
               _newFocusIndicatorFrame = null;
            }
            updateAfterStateChange();
            dispatchEvent(new ComponentEvent(ComponentEvent.STATE_CHANGE));
            invalidate(InvalidationType.SIZE);
         }
         if(isInvalid(InvalidationType.DATA) || isInvalid(InvalidationType.STATE))
         {
            this.updateText();
            if(autoSize != TextFieldAutoSize.NONE)
            {
               invalidateSize();
            }
         }
         if(isInvalid(InvalidationType.SIZE))
         {
            if(!preventAutosizing)
            {
               alignForAutoSize();
               setActualSize(_width,_height);
            }
            if(!constraintsDisabled)
            {
               constraints.update(this.width,_height);
            }
         }
         if(isInvalid(InvalidationType.SIZE))
         {
            if(Boolean(parent) && parent.parent is ButtonBar)
            {
               (parent.parent as ButtonBar).invalidateSize();
            }
         }
         if(isInvalid(InvalidationType.SIZE) || isInvalid(InvalidationType.DATA))
         {
            this.icon.width = 27 / scaleX;
            this.icon.x = ((textField as TextField).x + (textField as TextField).getLineMetrics(0).x - this.icon.width) / scaleX;
         }
      }
      
      protected function close(param1:Event) : void
      {
         ExternalInterface.call("chat_tab_close",_data.id);
      }
      
      override protected function setState(param1:String) : void
      {
         var _loc6_:String = null;
         var _loc7_:uint = 0;
         var _loc8_:uint = 0;
         var _loc9_:String = null;
         if(Boolean(_data) && _data is Object)
         {
            _state = param1;
         }
         var _loc2_:Vector.<String> = getStatePrefixes();
         var _loc3_:Array = _stateMap[param1];
         if(_loc3_ == null || _loc3_.length == 0)
         {
            return;
         }
         var _loc4_:uint = _loc2_.length;
         var _loc5_:uint = 0;
         while(_loc5_ < _loc4_)
         {
            _loc6_ = _loc2_[_loc5_];
            _loc7_ = _loc3_.length;
            _loc8_ = 0;
            while(_loc8_ < _loc7_)
            {
               _loc9_ = _loc6_ + _loc3_[_loc8_];
               if(_labelHash[_loc9_])
               {
                  _newFrame = _loc9_;
                  invalidateState();
                  return;
               }
               _loc8_++;
            }
            _loc5_++;
         }
      }
      
      protected function stepClose(param1:Event) : void
      {
         var _loc2_:int = Math.max(this.width - 20,80);
         this._actualWidth = _loc2_;
         if(this.background)
         {
            this.background.width = _loc2_;
         }
         invalidateSize();
         if(this.width <= 80)
         {
            removeEventListener(param1.type,this.stepClose);
            ExternalInterface.call("chat_tab_close",_data.id);
            return;
         }
      }
      
      protected function step(param1:Event) : void
      {
         var _loc2_:int = Math.min(this.width + 25,this._maxSize);
         this._actualWidth = _loc2_;
         if(this.background)
         {
            this.background.width = _loc2_;
         }
         invalidateSize();
         if(this.width >= this._maxSize)
         {
            removeEventListener(param1.type,this.step);
            return;
         }
      }
   }
}

