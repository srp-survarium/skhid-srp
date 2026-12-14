package survarium.chat
{
   import fl.transitions.easing.Strong;
   import flash.display.MovieClip;
   import flash.text.StyleSheet;
   import flash.utils.clearTimeout;
   import flash.utils.setTimeout;
   import scaleform.clik.motion.Tween;
   
   public class MessageLogList extends MovieClip
   {
      
      protected var _fastHideTime:int = 2000;
      
      protected var _longHideTime:int = 7000;
      
      protected var _isHiding:Boolean = true;
      
      protected var _messages:Array = new Array();
      
      protected var _renderers:Array = new Array();
      
      protected var _targets:Array = new Array();
      
      protected var _style:StyleSheet;
      
      protected var _move_tween:Tween;
      
      protected var _item_tweens:Array;
      
      protected var _tm:int = -1;
      
      protected var _move:Number = 0;
      
      protected var _height:int = 0;
      
      public function MessageLogList()
      {
         super();
         this._height = height;
         this._move_tween = new Tween(500,this,{"move":0},{"ease":Strong.easeOut});
         this._move_tween.paused = true;
      }
      
      public function get numMessages() : int
      {
         return this._renderers.length;
      }
      
      public function set styleSheet(param1:StyleSheet) : void
      {
         this._style = param1;
      }
      
      public function setText(param1:String) : void
      {
         var _loc3_:MovieClip = null;
         var _loc2_:uint = 0;
         while(_loc2_ < this._renderers.length)
         {
            removeChild(this._renderers[_loc2_]);
            _loc2_++;
         }
         if(!this._renderers.length)
         {
            _loc3_ = new MessageRenderer();
         }
         else
         {
            _loc3_ = this._renderers[0];
         }
         this._renderers.length = 0;
         this._targets.length = 0;
         _loc3_.textContainer.textField.styleSheet = this._style;
         _loc3_.y = 0;
         var _loc4_:Array = param1.split("\n");
         while(_loc4_.length > 10)
         {
            _loc4_.shift();
         }
         param1 = _loc4_.join("\n");
         _loc3_.textField.htmlText = param1;
         addChild(_loc3_);
         this._targets[this._renderers.length] = _loc3_.y;
         this._renderers.push(_loc3_);
         this.clearTimer();
         this.validateRenderers();
      }
      
      public function addText(param1:String) : void
      {
         this.addMessage(param1,true);
      }
      
      public function addMessage(param1:String, param2:Boolean = false) : void
      {
         var _loc5_:Array = null;
         var _loc3_:MovieClip = new MessageRenderer();
         _loc3_.textContainer.textField.styleSheet = this._style;
         if(!param2)
         {
            _loc3_.textContainer.alpha = 0;
            _loc3_.textContainer.textField.htmlText = param1;
         }
         else
         {
            _loc5_ = param1.split("\n");
            while(_loc5_.length > 10)
            {
               _loc5_.shift();
            }
            param1 = _loc5_.join("\n");
            _loc3_.textContainer.textField.htmlText = param1;
         }
         _loc3_.y = this.items_height();
         addChild(_loc3_);
         var _loc4_:uint = this._renderers.length;
         this._targets[_loc4_] = _loc3_.y;
         if(!param2)
         {
            new Tween(500,_loc3_.textContainer,{"alpha":1},{"ease":Strong.easeOut});
         }
         this._renderers.push(_loc3_);
         this._messages.push(_loc3_);
         this.clearTimer();
         this.validateRenderers();
         if(this._isHiding)
         {
            this._tm = setTimeout(this.hideItem,this._longHideTime);
         }
      }
      
      public function reset() : void
      {
         var _loc2_:uint = 0;
         var _loc3_:MovieClip = null;
         this._move_tween.reset();
         this._move_tween.paused = true;
         var _loc1_:uint = 0;
         this._renderers.length = 0;
         _loc2_ = 0;
         while(_loc2_ < this._messages.length)
         {
            _loc3_ = new MessageRenderer();
            _loc3_.textContainer.textField.styleSheet = this._style;
            _loc3_.textContainer.textField.htmlText = this._messages[_loc2_].textContainer.textField.htmlText;
            if(this._messages[_loc2_].parent)
            {
               removeChild(this._messages[_loc2_]);
            }
            addChild(_loc3_);
            _loc3_.y = _loc1_;
            _loc3_.alpha = 1;
            this._targets[_loc2_] = _loc3_.y;
            this._renderers.push(_loc3_);
            this._messages[_loc2_] = _loc3_;
            _loc1_ += uint(_loc3_.textContainer.textField.textHeight);
            _loc2_++;
         }
         if(this._tm != -1)
         {
            clearTimeout(this._tm);
            this._tm = setTimeout(this.hideItem,this._longHideTime);
         }
      }
      
      public function showLastMessages() : void
      {
         if(this._messages.length == this._renderers.length || Boolean(this._renderers[0]) && Boolean(this._renderers[0].fake))
         {
            return;
         }
         this._move_tween.reset();
         this._move_tween.paused = true;
         var _loc1_:MovieClip = new MessageRenderer();
         _loc1_.textContainer.textField.styleSheet = this._style;
         _loc1_.fake = true;
         var _loc2_:String = "";
         var _loc3_:uint = 0;
         while(_loc3_ < this._messages.length - this._renderers.length)
         {
            _loc2_ += this._messages[_loc3_].textContainer.textField.htmlText;
            _loc3_++;
         }
         _loc1_.textContainer.textField.htmlText = _loc2_;
         var _loc4_:uint = uint(_loc1_.textContainer.textField.textHeight);
         _loc3_ = 0;
         while(_loc3_ < this._renderers.length)
         {
            this._targets[_loc3_] += _loc4_;
            this._renderers[_loc3_].y = this._targets[_loc3_];
            _loc3_++;
         }
         _loc1_.y = 0;
         addChild(_loc1_);
         this._targets.unshift(0);
         this._renderers.unshift(_loc1_);
         if(this._tm != -1)
         {
            clearTimeout(this._tm);
            this._tm = setTimeout(this.hideItem,this._longHideTime);
         }
      }
      
      public function clear(param1:Boolean = false) : void
      {
         var _loc2_:uint = 0;
         while(_loc2_ < this._renderers.length)
         {
            removeChild(this._renderers[_loc2_]);
            _loc2_++;
         }
         this._renderers.length = 0;
         this._targets.length = 0;
         if(param1)
         {
            this._messages.length = 0;
         }
      }
      
      public function stopHideout() : void
      {
         this._isHiding = false;
         clearTimeout(this._tm);
      }
      
      public function resumeHideout() : void
      {
         this._isHiding = true;
         this._tm = setTimeout(this.hideItem,this._fastHideTime);
      }
      
      override public function toString() : String
      {
         return "[MessageLogList " + name + "]";
      }
      
      protected function set move(param1:Number) : void
      {
         var _loc2_:int = 0;
         while(_loc2_ < this._renderers.length)
         {
            this._renderers[_loc2_].y = this._targets[_loc2_] + param1;
            _loc2_++;
         }
         this._move = param1;
      }
      
      protected function get move() : Number
      {
         return this._move;
      }
      
      protected function clearTimer() : void
      {
         if(this._tm != -1)
         {
            clearTimeout(this._tm);
            this._tm = -1;
         }
      }
      
      protected function hideItem() : void
      {
         var _loc1_:uint = 0;
         var _loc2_:MovieClip = this._renderers[_loc1_];
         if(!_loc2_ || !_loc2_.parent)
         {
            return;
         }
         if(this._tm != -1)
         {
            clearTimeout(this._tm);
            this._tm = setTimeout(this.hideItem,this._fastHideTime);
         }
         var _loc3_:int = int(uint(this._renderers[_loc1_].textContainer.textField.textHeight));
         new Tween(500,this._renderers[_loc1_],{
            "y":this._targets[_loc1_] = this._targets[_loc1_] - 10,
            "alpha":0
         },{
            "ease":Strong.easeOut,
            "onComplete":this._renderers[_loc1_].clear
         });
         this._renderers.splice(_loc1_,1);
         this._targets.splice(_loc1_,1);
         _loc1_ = 0;
         while(_loc1_ < this._renderers.length)
         {
            this._targets[_loc1_] -= _loc3_;
            _loc1_++;
         }
         this._move += _loc3_;
         this._move_tween.reset();
         this._move_tween.paused = true;
         this._move_tween = new Tween(500,this,{"move":0},{"ease":Strong.easeOut});
      }
      
      protected function items_height() : uint
      {
         var _loc3_:MovieClip = null;
         var _loc1_:uint = 0;
         var _loc2_:uint = 0;
         while(_loc2_ < this._renderers.length)
         {
            _loc3_ = this._renderers[_loc2_];
            if(_loc3_.parent)
            {
               _loc1_ += uint(_loc3_.textContainer.textField.textHeight);
            }
            _loc2_++;
         }
         return _loc1_;
      }
      
      protected function messages_height() : uint
      {
         var _loc3_:MovieClip = null;
         var _loc1_:uint = 0;
         var _loc2_:uint = 0;
         while(_loc2_ < this._messages.length)
         {
            _loc3_ = this._messages[_loc2_];
            _loc1_ += uint(_loc3_.textContainer.textField.textHeight);
            _loc2_++;
         }
         return _loc1_;
      }
      
      protected function validateRenderers() : void
      {
         while(this._height < this.messages_height())
         {
            this._messages.splice(0,1);
         }
         while(this._height < this.items_height())
         {
            this.hideItem();
         }
      }
   }
}

